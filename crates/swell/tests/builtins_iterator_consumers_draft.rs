//! The consuming methods of `%Iterator.prototype%` (`story:iterator-consumers`) against a
//! reference written in script from the pinned draft (`#sec-iteratorprototype.every` and its
//! siblings, `#sec-getiteratordirect`, `#sec-iteratorclose`). The reference makes every read and
//! call that the draft makes on a logging Proxy, and the method must leave the same log and the
//! same answer or throw. The single-property cases (shape, callback arguments, the Array of
//! `toArray`, another realm) are beside them. The bounds the methods promise are in
//! `builtins_iterator_consumers`. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

/// The reference. `attempt` runs a call and answers its outcome and the log of reads and calls.
const PRELUDE: &str = r##"
var log = [];
var DONE = {};
function isObj(v) { return (typeof v === 'object' && v !== null) || typeof v === 'function'; }
function fmt(v) {
  if (Array.isArray(v)) return '[' + v.map(fmt).join(';') + ']';
  if (typeof v === 'object' && v !== null) return 'obj';
  if (typeof v === 'bigint') return v + 'n';
  return String(v);
}
function attempt(fn) {
  log = [];
  var out;
  try { out = 'ret:' + fmt(fn()); } catch (e) { out = 'throw:' + (e && e.name); }
  return out + '|' + log.join();
}
function mkRes(done, value, sc, k) {
  var r = {};
  Object.defineProperty(r, 'done', { get: function () {
    log.push('get done'); if (sc.doneThrowAt === k) throw { name: 'DoneThrow' }; return done; } });
  Object.defineProperty(r, 'value', { get: function () {
    log.push('get value'); if (sc.valueThrowAt === k) throw { name: 'ValueThrow' }; return value; } });
  return r;
}
function mkIter(sc) {
  var calls = 0;
  var target = {};
  var nextFn = function () {
    log.push('call next');
    var k = calls++;
    if (sc.nextThrowAt === k) throw { name: 'NextThrow' };
    if (sc.nextPrimAt === k) return 5;
    return k < sc.items.length ? mkRes(false, sc.items[k], sc, k) : mkRes(true, undefined, sc, k);
  };
  target.next = sc.nextKind === 'notcallable' ? 3 : nextFn;
  var retFn = function () {
    log.push('call return');
    if (sc.ret === 'throw') throw { name: 'RetThrow' };
    if (sc.ret === 'prim') return 7;
    return {};
  };
  if (sc.ret === 'getterthrow') {
    Object.defineProperty(target, 'return', { get: function () { throw { name: 'RetGetThrow' }; } });
  } else if (sc.ret === 'notcallable') { target.return = 5; }
  else if (sc.ret === 'null') { target.return = null; }
  else if (sc.ret !== 'undef') { target.return = retFn; }
  return new Proxy(target, { get: function (t, k) { log.push('get ' + String(k)); return t[k]; } });
}
function mkCb(sc, kind) {
  var n = 0;
  return function () {
    log.push('cb:' + Array.prototype.join.call(arguments, '/') + '#' + arguments.length);
    var k = n++;
    if (sc.cbThrowAt === k) throw { name: 'CbThrow' };
    if (kind === 'reduce') return arguments[0] + arguments[1];
    if (kind === 'forEach') return undefined;
    var flip = sc.decideAt === k;
    return kind === 'every' ? !flip : flip;
  };
}
function iclose(o, abrupt, answer) {
  var threw = false, inner, r, has = false;
  try {
    var m = o.return;
    if (m === undefined || m === null) { m = undefined; }
    else if (typeof m !== 'function') throw new TypeError('r');
    if (m !== undefined) { has = true; r = m.call(o); }
  } catch (e) { threw = true; inner = e; }
  if (!has && !threw) { if (abrupt) throw abrupt.v; return answer; }
  if (abrupt) throw abrupt.v;
  if (threw) throw inner;
  if (!isObj(r)) throw new TypeError('r');
  return answer;
}
function stepValue(o, rec) {
  var r = rec.next.call(o);
  if (!isObj(r)) throw new TypeError('n');
  if (r.done) return DONE;
  return r.value;
}
function direct(o) { return { next: o.next }; }
function search(o, f, kind) {
  if (!isObj(o)) throw new TypeError('t');
  if (typeof f !== 'function') iclose(o, { v: new TypeError('c') });
  var rec = direct(o), counter = 0;
  for (;;) {
    var v = stepValue(o, rec);
    if (v === DONE) return kind === 'every' ? true : kind === 'some' ? false : undefined;
    var r;
    try { r = f.call(undefined, v, counter); } catch (e) { iclose(o, { v: e }); }
    var b = !!r;
    if (kind === 'every' ? !b : b) {
      return iclose(o, null, kind === 'find' ? v : kind === 'every' ? false : true);
    }
    counter++;
  }
}
var REF = {
  every: function (o, f) { return search(o, f, 'every'); },
  some: function (o, f) { return search(o, f, 'some'); },
  find: function (o, f) { return search(o, f, 'find'); },
  forEach: function (o, f) {
    if (!isObj(o)) throw new TypeError('t');
    if (typeof f !== 'function') iclose(o, { v: new TypeError('c') });
    var rec = direct(o), counter = 0;
    for (;;) {
      var v = stepValue(o, rec);
      if (v === DONE) return undefined;
      try { f.call(undefined, v, counter); } catch (e) { iclose(o, { v: e }); }
      counter++;
    }
  },
  reduce: function (o, f, hasInit, init) {
    if (!isObj(o)) throw new TypeError('t');
    if (typeof f !== 'function') iclose(o, { v: new TypeError('c') });
    var rec = direct(o), acc, counter;
    if (!hasInit) {
      acc = stepValue(o, rec);
      if (acc === DONE) throw new TypeError('empty');
      counter = 1;
    } else { acc = init; counter = 0; }
    for (;;) {
      var v = stepValue(o, rec);
      if (v === DONE) return acc;
      try { acc = f.call(undefined, acc, v, counter); } catch (e) { iclose(o, { v: e }); }
      counter++;
    }
  },
  includes: function (o, search, skipped) {
    if (!isObj(o)) throw new TypeError('t');
    var toSkip;
    if (skipped === undefined) toSkip = 0;
    else {
      if (!(typeof skipped === 'number' &&
            (skipped === Infinity || skipped === -Infinity ||
             (isFinite(skipped) && Math.floor(skipped) === skipped)))) {
        iclose(o, { v: new TypeError('s') });
      }
      toSkip = skipped;
      if (toSkip < 0) iclose(o, { v: new RangeError('s') });
      if (isFinite(toSkip) && toSkip > 9007199254740991) iclose(o, { v: new RangeError('s') });
    }
    var rec = direct(o), n = 0;
    for (;;) {
      var v = stepValue(o, rec);
      if (v === DONE) return false;
      if (n < toSkip) n++;
      else if (v === search || (v !== v && search !== search)) return iclose(o, null, true);
    }
  },
  toArray: function (o) {
    if (!isObj(o)) throw new TypeError('t');
    var rec = direct(o), items = [];
    for (;;) {
      var v = stepValue(o, rec);
      if (v === DONE) return items;
      items.push(v);
    }
  }
};
var RETS = FULL ? ['undef', 'obj', 'throw', 'prim', 'getterthrow', 'notcallable', 'null']
                : ['undef', 'throw'];
var BASES = [
  { items: [] }, { items: [1] }, { items: [1, 2, 3] },
  { items: [1, 2, 3], nextThrowAt: 1 }, { items: [1, 2, 3], nextPrimAt: 1 },
  { items: [1, 2, 3], doneThrowAt: 1 }, { items: [1, 2, 3], valueThrowAt: 1 },
  { items: [1, 2, 3], nextKind: 'notcallable' }, { items: [1, 2, 3], cbThrowAt: 1 },
  { items: [1, 2, 3], decideAt: 0 }, { items: [1, 2, 3], decideAt: 1 },
  { items: [1, 2, 3], decideAt: 2 }
];
if (!FULL) BASES = [{ items: [1, 2, 3] }, { items: [1, 2, 3], nextThrowAt: 1 }, { items: [1, 2, 3], cbThrowAt: 1 }, { items: [1, 2, 3], decideAt: 1 }];
var SCS = [];
RETS.forEach(function (r) {
  BASES.forEach(function (b) {
    var s = {};
    for (var k in b) s[k] = b[k];
    s.ret = r;
    SCS.push(s);
  });
});
var bad = [], runs = 0;
function same(name, sc, extra, got, want) {
  runs++; var a = attempt(got), b = attempt(want);
  if (a !== b) bad.push(name + ' ' + JSON.stringify(sc, function (k, v) { return typeof v === 'bigint' ? v + 'n' : v; }) + ' ' + extra + '\n  got  ' + a + '\n  want ' + b);
}
var P = Iterator.prototype;
"##;

/// Run `body` after [`PRELUDE`] in a fresh agent; the answer is the text of `bad`.
fn differential(body: &str) {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let full = if cfg!(feature = "collect-every-safe-point") {
        "false"
    } else {
        "true"
    };
    let source = format!(
        "var FULL = {full};\n{PRELUDE}\n{body}\nbad.length + ':' + runs + '\\n' + bad.slice(0, 6).join('\\n');"
    );
    let outcome = eval_text(&mut agent, &realm, &source);
    match outcome {
        Outcome::Normal(text) => {
            eprintln!("runs: {}", text.lines().next().unwrap_or(""));
            assert!(
                text.starts_with("\"0:") && !text.starts_with("\"0:0\n"),
                "differences from the draft: {text}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// `every`, `some` or `find` against the draft: over each iterator and `return` of the matrix,
/// and with an argument that is not callable. One test per method, so that each has its own
/// agent and stays under the bounds of the collect mode.
fn search_matches_the_draft(method: &str) {
    let body = r##"
['METHOD'].forEach(function (m) {
  SCS.forEach(function (sc) {
    same(m, sc, '', function () { return P[m].call(mkIter(sc), mkCb(sc, m)); },
         function () { return REF[m](mkIter(sc), mkCb(sc, m)); });
  });
  RETS.forEach(function (r) {
    (FULL ? [undefined, null, 1, 's', {}, Symbol()] : [undefined, 1]).forEach(function (arg) {
      var sc = { items: [1, 2], ret: r };
      same(m, sc, 'arg ' + String(arg), function () { return P[m].call(mkIter(sc), arg); },
           function () { return REF[m](mkIter(sc), arg); });
    });
  });
});
"##;
    differential(&body.replace("METHOD", method));
}

#[test]
fn every_matches_the_draft() {
    search_matches_the_draft("every");
}

#[test]
fn some_matches_the_draft() {
    search_matches_the_draft("some");
}

#[test]
fn find_matches_the_draft() {
    search_matches_the_draft("find");
}

#[test]
fn for_each_matches_the_draft() {
    differential(
        r##"
SCS.forEach(function (sc) {
  same('forEach', sc, '', function () { return P.forEach.call(mkIter(sc), mkCb(sc, 'forEach')); },
       function () { return REF.forEach(mkIter(sc), mkCb(sc, 'forEach')); });
});
RETS.forEach(function (r) {
  [undefined, 1, {}].forEach(function (arg) {
    var sc = { items: [1, 2], ret: r };
    same('forEach', sc, 'arg ' + String(arg), function () { return P.forEach.call(mkIter(sc), arg); },
         function () { return REF.forEach(mkIter(sc), arg); });
  });
});
"##,
    );
}

#[test]
fn reduce_without_an_initial_value_matches_the_draft() {
    differential(
        r##"
SCS.forEach(function (sc) {
  same('reduce', sc, 'noinit', function () { return P.reduce.call(mkIter(sc), mkCb(sc, 'reduce')); },
       function () { return REF.reduce(mkIter(sc), mkCb(sc, 'reduce'), false); });
});
"##,
    );
}

#[test]
fn reduce_with_an_initial_value_matches_the_draft() {
    differential(
        r##"
SCS.forEach(function (sc) {
  same('reduce', sc, 'init0', function () { return P.reduce.call(mkIter(sc), mkCb(sc, 'reduce'), 10); },
       function () { return REF.reduce(mkIter(sc), mkCb(sc, 'reduce'), true, 10); });
  same('reduce', sc, 'initU', function () { return P.reduce.call(mkIter(sc), mkCb(sc, 'reduce'), undefined); },
       function () { return REF.reduce(mkIter(sc), mkCb(sc, 'reduce'), true, undefined); });
});
"##,
    );
}

#[test]
fn reduce_with_an_argument_that_is_not_callable_matches_the_draft() {
    differential(
        r##"
RETS.forEach(function (r) {
  [undefined, 1, {}].forEach(function (arg) {
    var sc = { items: [1, 2], ret: r };
    same('reduce', sc, 'arg ' + String(arg), function () { return P.reduce.call(mkIter(sc), arg, 0); },
         function () { return REF.reduce(mkIter(sc), arg, true, 0); });
    same('reduce', sc, 'arg ' + String(arg), function () { return P.reduce.call(mkIter(sc), arg); },
         function () { return REF.reduce(mkIter(sc), arg, false); });
  });
});
"##,
    );
}

#[test]
fn to_array_matches_the_draft() {
    differential(
        r##"
SCS.forEach(function (sc) {
  same('toArray', sc, '', function () { return P.toArray.call(mkIter(sc)); },
       function () { return REF.toArray(mkIter(sc)); });
});
"##,
    );
}

#[test]
fn includes_over_each_iterator_matches_the_draft() {
    differential(
        r##"
SCS.forEach(function (sc) {
  (FULL ? [[2, undefined], [9, undefined], [3, 2]] : [[2, undefined], [3, 2]]).forEach(function (a) {
    same('includes', sc, JSON.stringify(a), function () { return P.includes.call(mkIter(sc), a[0], a[1]); },
         function () { return REF.includes(mkIter(sc), a[0], a[1]); });
  });
});
"##,
    );
}

#[test]
fn includes_with_each_skipped_elements_matches_the_draft() {
    differential(
        r##"
var skips = [undefined, 0, -0, 1, 2, 3, 1.5, -1.5, -0.5, NaN, '1', 1n, -1, -Infinity, Infinity,
             Math.pow(2, 53) - 1, Math.pow(2, 53), null, true, {}, Symbol(), 1e300, -1e-300];
if (!FULL) skips = [undefined, 0, -0, 1.5, -1.5, 1n, -1, Infinity, Math.pow(2, 53)];
RETS.forEach(function (r) {
  skips.forEach(function (skip) {
    var sc = { items: [1, 2, 3], ret: r };
    same('includes', sc, 'skip ' + fmt(skip), function () { return P.includes.call(mkIter(sc), 1, skip); },
         function () { return REF.includes(mkIter(sc), 1, skip); });
  });
});
"##,
    );
}

/// The this value that is not an Object throws a TypeError before any read of an argument; the
/// arguments are Proxies that log every operation; the method's own length and arity.
#[test]
fn a_this_that_is_not_an_object_reads_no_argument() {
    let source = r##"
var seen = [];
var spy = new Proxy({}, {
  get: function (t, k) { seen.push('get ' + String(k)); },
  has: function () { seen.push('has'); return false; },
  getPrototypeOf: function () { seen.push('gpo'); return null; },
  ownKeys: function () { seen.push('keys'); return []; }
});
var spyFn = new Proxy(function () {}, {
  get: function (t, k) { seen.push('fget ' + String(k)); },
  apply: function () { seen.push('apply'); }
});
var out = [];
[undefined, null, 1, 'a', true, Symbol(), 1n].forEach(function (self) {
  ['every', 'find', 'forEach', 'includes', 'reduce', 'some', 'toArray'].forEach(function (m) {
    try { Iterator.prototype[m].call(self, spyFn, spy, spy); out.push('no throw ' + m); }
    catch (e) { if (!(e instanceof TypeError)) out.push(m + ' ' + e); }
  });
});
out.push(seen.join());
out.join('|');
"##;
    assert_eq!(run_in_fresh(source), normal("\"\""));
}

fn run_in_fresh(source: &str) -> Outcome {
    support::script::run(limits(), source)
}

/// The shape of each method: name, length, attributes, no `prototype`, not a constructor.
#[test]
fn each_method_has_the_shape_of_a_builtin() {
    let source = r##"
var out = [];
var expect = { every: 1, find: 1, forEach: 1, includes: 1, reduce: 1, some: 1, toArray: 0 };
for (var m in expect) {
  var d = Object.getOwnPropertyDescriptor(Iterator.prototype, m);
  var f = d.value;
  if (!(d.writable && !d.enumerable && d.configurable)) out.push(m + ' attrs');
  if (f.name !== m) out.push(m + ' name ' + f.name);
  if (f.length !== expect[m]) out.push(m + ' length ' + f.length);
  if (Object.prototype.hasOwnProperty.call(f, 'prototype')) out.push(m + ' prototype');
  if (Object.getPrototypeOf(f) !== Function.prototype) out.push(m + ' proto');
  try { new f(); out.push(m + ' constructible'); } catch (e) { if (!(e instanceof TypeError)) out.push(m + ' ' + e); }
  try { Reflect.construct(function () {}, [], f); out.push(m + ' newtarget'); } catch (e) { if (!(e instanceof TypeError)) out.push(m + ' ' + e); }
  var names = Object.getOwnPropertyNames(f).join();
  if (names !== 'length,name') out.push(m + ' keys ' + names);
}
out.join('|');
"##;
    assert_eq!(run_in_fresh(source), normal("\"\""));
}

/// The callback is called with this undefined: the global object in sloppy code, undefined in
/// strict code; arguments by count; the counter starts at 0, at 1 for reduce with no initial
/// value.
#[test]
fn callback_arguments_and_this() {
    let source = r##"
var out = [];
var it = function () { var i = 0; return { __proto__: Iterator.prototype,
  next: function () { return i++ < 2 ? { value: 'v' + i, done: false } : { done: true }; } }; };
var sloppy = function () { out.push(String(this === globalThis) + ':' + arguments.length + ':' + Array.prototype.join.call(arguments, '/')); return false; };
var strict = function () { 'use strict'; out.push(String(this) + ':' + arguments.length); return false; };
it().some(sloppy); it().every(function () { return sloppy.apply(this, arguments) || true; });
it().find(sloppy); it().forEach(sloppy); it().some(strict); it().forEach(strict);
it().reduce(function () { out.push(String(this === globalThis) + ':' + Array.prototype.join.call(arguments, '/')); return 'a'; });
it().reduce(function () { out.push(Array.prototype.join.call(arguments, '/')); return 'a'; }, 'i');
it().reduce(function () { out.push(arguments.length + ':' + String(arguments[0])); return 'a'; }, undefined);
out.join('|');
"##;
    assert_eq!(
        run_in_fresh(source),
        normal(
            "\"true:2:v1/0|true:2:v2/1|true:2:v1/0|true:2:v2/1|true:2:v1/0|true:2:v2/1|true:2:v1/0|true:2:v2/1|undefined:2|undefined:2|undefined:2|undefined:2|true:v1/v2/1|i/v1/0|a/v2/1|3:undefined|3:a\""
        )
    );
}

/// `toArray` makes an Array of the current realm without the script's `Array`, its species or
/// an index setter; it has no holes; its length is right at 0, 1 and many elements.
#[test]
fn to_array_makes_a_plain_array_of_the_realm() {
    let count = if cfg!(feature = "collect-every-safe-point") {
        40
    } else {
        3000
    };
    let source = format!(
        r##"
var s = ""; function put() {{ s += Array0.prototype.join.call(arguments, ",") + ","; }}
var Array0 = Array, proto = Array.prototype, objproto = Object.prototype;
var hits = 0;
Object.defineProperty(Array.prototype, '0', {{ set: function () {{ hits++; }}, configurable: true }});
Object.defineProperty(Array.prototype, '1', {{ set: function () {{ hits++; }}, configurable: true }});
Object.defineProperty(Object.prototype, '2', {{ set: function () {{ hits++; }}, configurable: true }});
Object.defineProperty(Array, Symbol.species, {{ get: function () {{ hits += 100; return Array0; }}, configurable: true }});
Array = function () {{ hits += 1000; }};
proto.constructor = function () {{ hits += 10000; }};
var r = Iterator.from([5, 6, 7]).toArray();
put(hits, Object.getPrototypeOf(r) === proto, Array0.isArray(r), r.length,
         Object.keys(r).join(), Object.getOwnPropertyDescriptor(r, '0').value,
         Object.getOwnPropertyDescriptor(r, '2').writable);
var e = Iterator.from([]).toArray();
put(e.length, Object.getPrototypeOf(e) === proto, Object.keys(e).length);
var one = Iterator.from([undefined]).toArray();
put(one.length, Object.prototype.hasOwnProperty.call(one, 0));
delete Array0.prototype[0]; delete Array0.prototype[1]; delete Object.prototype[2];
var big = Array0.prototype.values.call({{ length: {count} }}).toArray();
put(big.length, Object.keys(big).length, 'length' in big, Object.getOwnPropertyDescriptor(big, 'length').writable);
s;
"##
    );
    assert_eq!(
        run_in_fresh(&source),
        normal(&format!(
            "\"0,true,true,3,0,1,2,5,true,0,true,0,1,true,{count},{count},true,true,\""
        ))
    );
}

/// A realm other than the one of the method: the method taken off a prototype of one realm, run
/// over an object of another; the Array is of the realm of the method.
#[test]
fn another_realm_iterator_and_generator() {
    let source = r##"
var out = [];
var plain = { next: (function () { var i = 0; return function () { return i++ < 2 ? { value: i, done: false } : { done: true }; }; })() };
out.push(Iterator.prototype.toArray.call(plain).join());
var plain2 = { next: function () { return { done: true }; }, return: function () { out.push('ret'); return {}; } };
out.push(Iterator.prototype.some.call(plain2, function () { return true; }));
out.push(Iterator.prototype.includes.call(plain2, 1));
function* g() { try { yield 1; yield 2; yield 3; } finally { out.push('fin'); } }
out.push(g().some(function (v) { return v == 2; }));
out.push(g().find(function (v) { return v == 3; }));
out.push(g().includes(2, 1));
out.push(g().includes(1, 5));
out.push(g().every(function (v) { return v < 2; }));
out.push(g().reduce(function (a, b) { return a + b; }));
out.push(g().toArray().join());
try { g().forEach(function (v) { throw 7; }); } catch (e) { out.push('t' + e); }
out.join();
"##;
    assert_eq!(
        run_in_fresh(source),
        normal(
            "\"1,2,false,false,fin,true,fin,3,fin,true,fin,false,fin,false,fin,6,fin,1,2,3,fin,t7\""
        )
    );
}

/// The methods of one realm called with an iterator and a callback of another: the Array of
/// `toArray` and the errors are of the realm of the method, whose function is the running
/// execution context while it runs.
#[test]
fn a_method_of_another_realm_makes_its_own_arrays_and_errors() {
    let mut agent = agent_with(limits()).unwrap();
    let here = new_realm(&mut agent);
    let there = new_realm(&mut agent);
    let exported = support::script::eval(
        &mut agent,
        &there,
        "({ toArray: Iterator.prototype.toArray, some: Iterator.prototype.some,\n\
           reduce: Iterator.prototype.reduce, includes: Iterator.prototype.includes,\n\
           proto: Array.prototype, type: TypeError, range: RangeError });",
    );
    let swell::Outcome::Normal(root) = exported else {
        panic!("export failed")
    };
    let global_root = support::host::global(&mut agent, &here);
    agent
        .with_cx(&here, |cx| {
            let object = support::host::object(cx, &root);
            let global = support::host::object(cx, &global_root);
            for name in [
                "toArray", "some", "reduce", "includes", "proto", "type", "range",
            ] {
                let value = support::host::get(cx, object, name);
                let key = support::host::key(cx, &format!("there_{name}"));
                cx.set(global, key, value, true).unwrap().unwrap();
            }
        })
        .unwrap();
    let source = "var out = [];\n\
         var it = function () { var i = 0; return { __proto__: Iterator.prototype, next: function () {\n\
           return i++ < 2 ? { value: i, done: false } : { done: true }; },\n\
           return: function () { out.push('ret'); return {}; } }; };\n\
         var a = there_toArray.call(it());\n\
         out.push(Object.getPrototypeOf(a) === there_proto, Object.getPrototypeOf(a) === Array.prototype, a.length);\n\
         try { there_some.call(it(), 1); } catch (e) { out.push(e.constructor === there_type, e instanceof TypeError); }\n\
         try { there_includes.call(it(), 1, -1); } catch (e) { out.push(e.constructor === there_range, e instanceof RangeError); }\n\
         try { there_reduce.call(it(), function () {}); out.push('ok'); } catch (e) { out.push('t'); }\n\
         try { there_reduce.call(it(), 1); } catch (e) { out.push(e.constructor === there_type); }\n\
         out.join();";
    assert_eq!(
        eval_text(&mut agent, &here, source),
        normal("\"true,false,2,ret,true,false,ret,true,false,ok,ret,true\"")
    );
}

/// `includes` compares by SameValueZero: NaN equals NaN, +0 equals -0, a String equals the same
/// String only, a BigInt the same BigInt only, `undefined` and `null` only themselves; and a call
/// with no search element looks for `undefined`.
#[test]
fn includes_compares_by_same_value_zero() {
    differential(
        r##"
var vals = FULL ? [NaN, 0, -0, 'a', '1', 1, 1n, 2n, undefined, null, true, false, ''] : [NaN, 0, -0, 'a', 1n];
vals.forEach(function (item) {
  vals.forEach(function (needle) {
    var sc = { items: [item], ret: 'obj' };
    same('includes', sc, 'needle ' + fmt(needle) + (Object.is(needle, -0) ? '(-0)' : '') + (Object.is(item, -0) ? '(item -0)' : ''),
         function () { return P.includes.call(mkIter(sc), needle); },
         function () { return REF.includes(mkIter(sc), needle); });
  });
});
function viaValues(items, needle) { return Iterator.prototype.includes.call(items.values(), needle); }
[[[NaN], NaN, true], [[0], -0, true], [[-0], 0, true], [[1], '1', false], [[1n], 1, false],
 [[undefined], undefined, true], [[null], undefined, false], [[NaN], 0, false]].forEach(function (c) {
  runs++;
  if (viaValues(c[0], c[1]) !== c[2]) bad.push('direct ' + fmt(c[0]) + ' ' + fmt(c[1]));
});
runs++;
if ([undefined].values().includes() !== true) bad.push('no search element');
"##,
    );
}
