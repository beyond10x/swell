//! The cases of `story:iterator-lazy-helpers` read off the pinned draft (`Iterator.prototype.map`,
//! `filter`, `take`, `drop`, `flatMap`: `#sec-iteratorprototype.map` and its four neighbours), not
//! off the code: re-entry, the arguments, the helper protocol, the errors of each kind, a
//! collection inside each step, the endless sources, the cost of a round, HOST-280, the heap
//! after a loop of helpers and the depth of a chain. `builtins_iterator_lazy.rs` holds the
//! first cases of the unit. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, limits, realm, stack_with_room};
use support::script::{Outcome, define_function, eval, eval_text};
use support::stack::{
    BUILTINS_REENTRY, on_bounded_stack, reach_through, stack_agent, stack_limits, test_path,
};
use swell::{
    Agent, AgentState, Completion, Cx, HostCall, Limits, Outcome as HostOutcome, Realm,
    Termination, Value,
};

const STEP_LIMIT: u64 = if cfg!(feature = "collect-every-safe-point") {
    1_000
} else {
    10_000
};

/// The values of the smallest of the three sizes of a round test: 100; 3 with the feature
/// `collect-every-safe-point`, where every step of a script collects the whole heap.
const ROUND_VALUES: u64 = if cfg!(feature = "collect-every-safe-point") {
    3
} else {
    100
};

fn collect_now(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

fn fresh(limits: Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm_ref = realm(&mut agent);
    define_function(&mut agent, &realm_ref, "gc", 0, collect_now, false);
    (agent, realm_ref)
}

/// The lines a script that ends in `out.join('\n')` answered.
fn lines_of(outcome: Outcome) -> Vec<String> {
    match outcome {
        Outcome::Normal(text) => {
            let text = text
                .strip_prefix('"')
                .and_then(|t| t.strip_suffix('"'))
                .unwrap_or(&text)
                .to_string();
            text.split('\n').map(str::to_string).collect()
        }
        other => panic!("the script did not end normally: {other:?}"),
    }
}

fn assert_lines(script: &str, expected: &[&str]) {
    let (mut agent, realm_ref) = fresh(limits());
    let got = lines_of(eval_text(&mut agent, &realm_ref, script));
    let expected: Vec<String> = expected.iter().map(|s| s.to_string()).collect();
    assert_eq!(got, expected);
}

/// Each kind of helper is told the same thing about a source that re-enters the helper.
const REENTRY: &str = r#"
var out = [];
var h;
function name(f) { try { f(); return 'no throw'; } catch (e) { return e.name; } }
var reenters = 0, bad = 0;
function reenter() {
  reenters++;
  var a = name(function () { h.next(); });
  var b = name(function () { h.return(); });
  if (a !== 'TypeError' || b !== 'TypeError') bad++;
}
function source(where) {
  var n = 0;
  var s = { returns: 0 };
  s.next = function () {
    n++;
    if (where === 'next') reenter();
    var r = {};
    Object.defineProperty(r, 'done', { get: function () { if (where === 'done') reenter(); return n > 3; } });
    Object.defineProperty(r, 'value', { get: function () { if (where === 'value') reenter(); return n; } });
    return r;
  };
  s.return = function () { s.returns++; return {}; };
  return s;
}
var kinds = {
  map: function (s, cb) { return Iterator.prototype.map.call(s, function (v, i) { cb(); return v * 100 + i; }); },
  filter: function (s, cb) { return Iterator.prototype.filter.call(s, function (v, i) { cb(); return i % 2 === 0; }); },
  take: function (s, cb) { return Iterator.prototype.take.call(s, 2); },
  drop: function (s, cb) { return Iterator.prototype.drop.call(s, 1); },
  flatMap: function (s, cb) { return Iterator.prototype.flatMap.call(s, function (v, i) { cb(); return [v, i * 10]; }); }
};
KINDS.forEach(function (kind) {
  ['next', 'done', 'value', 'callback'].forEach(function (where) {
    var s = source(where);
    reenters = 0; bad = 0;
    h = kinds[kind](s, where === 'callback' ? reenter : function () {});
    var got = [];
    for (var k = 0; k < 20; k++) { var r = h.next(); if (r.done) break; got.push(r.value); }
    var afterEnd = s.returns;
    var again = h.next().done;
    h.return();
    out.push(kind + '/' + where + ': ' + got.join() + ' reenters=' + reenters + ' bad=' + bad + ' returns=' + afterEnd + '>' + s.returns + ' again=' + again);
  });
});
out.join('\n');
"#;

/// One kind of `REENTRY`: the values, the re-entries at each of the four places, the calls of
/// the source's `return` at the end.
fn reentry(kind: &str, got: &str, places: [u32; 4], returns: u32) {
    let [next, done, value, callback] = places;
    let want: Vec<String> = [
        ("next", next),
        ("done", done),
        ("value", value),
        ("callback", callback),
    ]
    .iter()
    .map(|(place, n)| {
        format!("{kind}/{place}: {got} reenters={n} bad=0 returns={returns}>{returns} again=true")
    })
    .collect();
    let refs: Vec<&str> = want.iter().map(String::as_str).collect();
    assert_lines(&format!("var KINDS = ['{kind}'];{REENTRY}"), &refs);
}

#[test]
fn reentry_map() {
    reentry("map", "100,201,302", [4, 4, 3, 3], 0);
}

#[test]
fn reentry_filter() {
    reentry("filter", "1,3", [4, 4, 3, 3], 0);
}

#[test]
fn reentry_take() {
    reentry("take", "1,2", [2, 2, 2, 0], 1);
}

#[test]
fn reentry_drop() {
    reentry("drop", "2,3", [4, 4, 2, 0], 0);
}

#[test]
fn reentry_flat_map() {
    reentry("flatMap", "1,0,2,10,3,20", [4, 4, 3, 3], 0);
}

/// The counter, `this` and the argument count of the callbacks.
const COUNTERS: &str = r#"
var out = [];
var rec = [];
function src() { var n = 0; return { next: function () { n++; return n > 4 ? { done: true } : { value: n, done: false }; } }; }
function cb(tag, answer) {
  return function (v, i) { 'use strict'; rec.push(tag + v + '@' + i + '#' + arguments.length + (this === undefined ? 'u' : 'x')); return answer(v, i); };
}
var m = Iterator.prototype.map.call(src(), cb('m', function (v) { return v; }));
var f = Iterator.prototype.filter.call(src(), cb('f', function (v, i) { return i % 2 === 0; }));
var x = Iterator.prototype.flatMap.call(src(), cb('x', function (v) { return [v, v]; }));
function drain(h) { var g = []; for (;;) { var r = h.next(); if (r.done) break; g.push(r.value); } return g.join(); }
out.push('map ' + drain(m));
out.push('filter ' + drain(f));
out.push('flatMap ' + drain(x));
out.push(rec.join(' '));
out.join('\n');
"#;

#[test]
fn callbacks_get_value_counter_and_no_this() {
    assert_lines(
        COUNTERS,
        &[
            "map 1,2,3,4",
            "filter 1,3",
            "flatMap 1,1,2,2,3,3,4,4",
            "m1@0#2u m2@1#2u m3@2#2u m4@3#2u f1@0#2u f2@1#2u f3@2#2u f4@3#2u x1@0#2u x2@1#2u x3@2#2u x4@3#2u",
        ],
    );
}

/// The arguments of the five methods against the pinned draft's order of steps.
const ARGUMENTS: &str = r#"
var out = [];
function mk() {
  var s = { returns: 0, nextReads: 0 };
  Object.defineProperty(s, 'next', { get: function () { s.nextReads++; return function () { return { done: true }; }; } });
  s.return = function () { s.returns++; return {}; };
  return s;
}
function attempt(method, arg, hasArg) {
  var s = mk();
  var res;
  try { if (hasArg) Iterator.prototype[method].call(s, arg); else Iterator.prototype[method].call(s); res = 'ok'; }
  catch (e) { res = e.name; }
  return res + ' returns=' + s.returns + ' nextReads=' + s.nextReads;
}
var limitsCases = [
  ['NaN', NaN], ['-0', -0], ['-1', -1], ['Inf', Infinity], ['-Inf', -Infinity], ['2^53', Math.pow(2, 53)],
  ['2^53-1', 9007199254740991], ['str3', '3'], ['strabc', 'abc'], ['-0.5', -0.5], ['null', null],
  ['true', true], ['throws', { valueOf: function () { throw new SyntaxError('v'); } }], ['big', 10n],
  ['sym', Symbol()], ['two', { valueOf: function () { return 2; } }]
];
LIMIT_METHODS.forEach(function (m) {
  limitsCases.forEach(function (c) { out.push(m + '(' + c[0] + '): ' + attempt(m, c[1], true)); });
  out.push(m + '(): ' + attempt(m, undefined, false));
});
CALLABLE_METHODS.forEach(function (m) {
  [['none', undefined, false], ['undefined', undefined, true], ['null', null, true], ['1', 1, true], ['str', 'x', true], ['obj', {}, true], ['sym', Symbol(), true]].forEach(function (c) {
    out.push(m + '(' + c[0] + '): ' + attempt(m, c[1], c[2]));
  });
  out.push(m + '(function): ' + attempt(m, function () {}, true));
  out.push(m + '(Math.max): ' + attempt(m, Math.max, true));
});
if (REST) {
var bad = [];
var touched = 0;
var arg = { valueOf: function () { touched++; return 1; } };
['map', 'filter', 'flatMap', 'take', 'drop'].forEach(function (m) {
  [undefined, null, 1, 's', true, Symbol(), 1n].forEach(function (t) {
    try { Iterator.prototype[m].call(t, arg); bad.push(m + ':no throw'); } catch (e) { if (e.name !== 'TypeError') bad.push(m + ':' + e.name); }
  });
});
out.push('this not an object: ' + (bad.length ? bad.join() : 'all TypeError') + ' touched=' + touched);
function withReturn(method, arg, ret) {
  var s = { next: function () { return { done: true }; }, return: ret };
  try { Iterator.prototype[method].call(s, arg); return 'ok'; } catch (e) { return e.name; }
}
out.push('take(NaN), return throws: ' + withReturn('take', NaN, function () { throw new SyntaxError('r'); }));
out.push('take(NaN), return answers 5: ' + withReturn('take', NaN, function () { return 5; }));
out.push('drop(-1), return throws: ' + withReturn('drop', -1, function () { throw new SyntaxError('r'); }));
out.push('map(1), return throws: ' + withReturn('map', 1, function () { throw new SyntaxError('r'); }));
out.push('flatMap(1), return answers 5: ' + withReturn('flatMap', 1, function () { return 5; }));
out.push('map(f), return throws, never read: ' + withReturn('map', function () {}, function () { throw new SyntaxError('r'); }));
var g = { get next() { throw new EvalError('n'); }, return: function () { out.push('CLOSED'); return {}; } };
['map', 'filter', 'flatMap'].forEach(function (m) { try { Iterator.prototype[m].call(g, function () {}); } catch (e) { out.push(m + ' next getter throws: ' + e.name); } });
['take', 'drop'].forEach(function (m) { try { Iterator.prototype[m].call(g, 1); } catch (e) { out.push(m + ' next getter throws: ' + e.name); } });
var s = mk();
var h = Iterator.prototype.map.call(s, function (v) { return v; });
h.next(); h.next(); h.return();
out.push('next read once: ' + s.nextReads);
}
out.join('\n');
"#;

fn argument_expectations(limit_methods: &[&str], callable: &[&str], rest: bool) -> Vec<String> {
    let mut want: Vec<String> = Vec::new();
    for m in limit_methods {
        for (label, answer) in [
            ("NaN", "RangeError returns=1 nextReads=0"),
            ("-0", "ok returns=0 nextReads=1"),
            ("-1", "RangeError returns=1 nextReads=0"),
            ("Inf", "ok returns=0 nextReads=1"),
            ("-Inf", "RangeError returns=1 nextReads=0"),
            ("2^53", "RangeError returns=1 nextReads=0"),
            ("2^53-1", "ok returns=0 nextReads=1"),
            ("str3", "ok returns=0 nextReads=1"),
            ("strabc", "RangeError returns=1 nextReads=0"),
            ("-0.5", "ok returns=0 nextReads=1"),
            ("null", "ok returns=0 nextReads=1"),
            ("true", "ok returns=0 nextReads=1"),
            ("throws", "SyntaxError returns=1 nextReads=0"),
            ("big", "TypeError returns=1 nextReads=0"),
            ("sym", "TypeError returns=1 nextReads=0"),
            ("two", "ok returns=0 nextReads=1"),
        ] {
            want.push(format!("{m}({label}): {answer}"));
        }
        want.push(format!("{m}(): RangeError returns=1 nextReads=0"));
    }
    for m in callable {
        for label in ["none", "undefined", "null", "1", "str", "obj", "sym"] {
            want.push(format!("{m}({label}): TypeError returns=1 nextReads=0"));
        }
        want.push(format!("{m}(function): ok returns=0 nextReads=1"));
        want.push(format!("{m}(Math.max): ok returns=0 nextReads=1"));
    }
    if rest {
        for line in [
            "this not an object: all TypeError touched=0",
            "take(NaN), return throws: RangeError",
            "take(NaN), return answers 5: RangeError",
            "drop(-1), return throws: RangeError",
            "map(1), return throws: TypeError",
            "flatMap(1), return answers 5: TypeError",
            "map(f), return throws, never read: ok",
            "map next getter throws: EvalError",
            "filter next getter throws: EvalError",
            "flatMap next getter throws: EvalError",
            "take next getter throws: EvalError",
            "drop next getter throws: EvalError",
            "next read once: 1",
        ] {
            want.push(line.to_string());
        }
    }
    want
}

fn arguments(limit_methods: &[&str], callable: &[&str], rest: bool) {
    let want = argument_expectations(limit_methods, callable, rest);
    let refs: Vec<&str> = want.iter().map(String::as_str).collect();
    let quote = |names: &[&str]| {
        let quoted: Vec<String> = names.iter().map(|n| format!("'{n}'")).collect();
        format!("[{}]", quoted.join(","))
    };
    let script = format!(
        "var LIMIT_METHODS = {}; var CALLABLE_METHODS = {}; var REST = {rest};{ARGUMENTS}",
        quote(limit_methods),
        quote(callable)
    );
    assert_lines(&script, &refs);
}

#[test]
fn arguments_take() {
    arguments(&["take"], &[], false);
}

#[test]
fn arguments_drop() {
    arguments(&["drop"], &[], false);
}

#[test]
fn arguments_callables() {
    arguments(&[], &["map", "filter", "flatMap"], false);
}

#[test]
fn arguments_this_and_close_order() {
    arguments(&[], &[], true);
}

/// The helper protocol on the five kinds.
const PROTOCOL: &str = r#"
var out = [];
function mkSource(limit) {
  var n = 0;
  var s = { calls: [] };
  s.next = function () { n++; s.calls.push('n' + n); return n > limit ? { done: true } : { value: n, done: false }; };
  s.return = function () { s.calls.push('r'); return {}; };
  return s;
}
var make = {
  map: function (s) { return Iterator.prototype.map.call(s, function (v) { return v; }); },
  filter: function (s) { return Iterator.prototype.filter.call(s, function () { return true; }); },
  take: function (s) { return Iterator.prototype.take.call(s, 2); },
  drop: function (s) { return Iterator.prototype.drop.call(s, 1); },
  flatMap: function (s) { return Iterator.prototype.flatMap.call(s, function (v) { return [v]; }); }
};
var kinds = [KIND];
if (PART === 'a') {
kinds.forEach(function (kind) {
  var s = mkSource(3); var h = make[kind](s);
  var r1 = h.return(); var r2 = h.return(); var r3 = h.next();
  out.push('return first ' + kind + ': ' + r1.done + ',' + r2.done + ',' + r3.done + ',' + r1.value + ' ' + s.calls.join());
});
kinds.forEach(function (kind) {
  var s = mkSource(3); var h = make[kind](s);
  var got = []; for (;;) { var r = h.next(); if (r.done) break; got.push(r.value); }
  var before = s.calls.join();
  h.next(); h.next(); h.return(); h.return();
  out.push('exhausted ' + kind + ': ' + got.join() + ' ' + before + ' | ' + s.calls.join());
});
kinds.forEach(function (kind) {
  var s = mkSource(3); var h = make[kind](s);
  var first = h.next().value; var r2 = h.return(); var r3 = h.return(); var r4 = h.next();
  out.push('mid ' + kind + ': ' + first + ' ' + s.calls.join() + ' ' + r2.done + r3.done + r4.done);
});
kinds.forEach(function (kind) {
  var s = { next: function () { return { value: 1, done: false }; } };
  var h = make[kind](s);
  h.next();
  var r = h.return();
  out.push('no return method ' + kind + ': ' + r.done + ' ' + h.next().done);
});
}
if (PART === 'late') {
var reads = 0;
var late = { next: function () { return { value: 1, done: false }; } };
Object.defineProperty(late, 'return', { configurable: true, get: function () { reads++; return function () { out.push('late return'); return {}; }; } });
var hm = Iterator.prototype.map.call(late, function (v) { return v; });
var ra = reads; hm.next(); var rb = reads; hm.return(); var rc = reads;
out.push('return reads ' + ra + rb + rc);
}
if (PART === 'b') {
var ctx = {};
var P = Object.getPrototypeOf(Iterator.prototype.map.call({ next: function () {} }, function () {}));
var orig = P.return;
P.return = function () {
  out.push(this === ctx.a ? 'map' : this === ctx.b ? 'filter' : this === ctx.t ? 'take' : 'other');
  return orig.call(this);
};
function chain() {
  var src = { n: 0, next: function () { this.n++; return { value: this.n, done: false }; }, return: function () { out.push('src'); return {}; } };
  ctx.a = Iterator.prototype.map.call(src, function (v) { return v; });
  ctx.b = Iterator.prototype.filter.call(ctx.a, function () { return true; });
  ctx.t = Iterator.prototype.take.call(ctx.b, 2);
}
chain();
var v1 = ctx.t.next().value; var rr = ctx.t.return();
out.push('chain return ' + v1 + ' ' + rr.done);
chain();
var w1 = ctx.t.next().value; var w2 = ctx.t.next().value; var w3 = ctx.t.next(); var w4 = ctx.t.next();
out.push('chain exhausted ' + w1 + w2 + w3.done + w4.done);
P.return = orig;
var plain = Iterator.prototype.map.call({ i: 0, next: function () { return { value: this.i++, done: this.i > 3 }; } }, function (v, c) { return v + ':' + c; });
var pv = []; for (;;) { var pr = plain.next(); if (pr.done) break; pv.push(pr.value); }
out.push('plain object ' + pv.join());
}
out.join('\n');
"#;

/// The protocol of one kind: `return` before any `next`, a source that ends, `return` in the
/// middle, a source without `return`.
fn protocol(kind: &str, exhausted: &str, mid: &str) {
    let want = [
        format!("return first {kind}: true,true,true,undefined r"),
        format!("exhausted {kind}: {exhausted}"),
        format!("mid {kind}: {mid}"),
        format!("no return method {kind}: true true"),
    ];
    let refs: Vec<&str> = want.iter().map(String::as_str).collect();
    assert_lines(
        &format!("var KIND = '{kind}'; var PART = 'a';{PROTOCOL}"),
        &refs,
    );
}

#[test]
fn helper_protocol_map() {
    protocol(
        "map",
        "1,2,3 n1,n2,n3,n4 | n1,n2,n3,n4",
        "1 n1,r truetruetrue",
    );
}

#[test]
fn helper_protocol_filter() {
    protocol(
        "filter",
        "1,2,3 n1,n2,n3,n4 | n1,n2,n3,n4",
        "1 n1,r truetruetrue",
    );
}

#[test]
fn helper_protocol_take() {
    protocol("take", "1,2 n1,n2,r | n1,n2,r", "1 n1,r truetruetrue");
}

#[test]
fn helper_protocol_drop() {
    protocol(
        "drop",
        "2,3 n1,n2,n3,n4 | n1,n2,n3,n4",
        "2 n1,n2,r truetruetrue",
    );
}

#[test]
fn helper_protocol_flat_map() {
    protocol(
        "flatMap",
        "1,2,3 n1,n2,n3,n4 | n1,n2,n3,n4",
        "1 n1,r truetruetrue",
    );
}

/// The `return` method of the underlying iterator is read when the helper closes, not before.
#[test]
fn helper_reads_return_of_the_underlying_iterator_when_it_closes() {
    assert_lines(
        &format!("var KIND = 'map'; var PART = 'late';{PROTOCOL}"),
        &["late return", "return reads 001"],
    );
}

#[test]
fn a_chain_of_helpers_closes_innermost_last() {
    assert_lines(
        &format!("var KIND = 'map'; var PART = 'b';{PROTOCOL}"),
        &[
            "take",
            "filter",
            "map",
            "src",
            "chain return 1 true",
            "filter",
            "map",
            "src",
            "chain exhausted 12truetrue",
            "plain object 0:0,1:1,2:2",
        ],
    );
}

/// The behaviour that is `flatMap`'s, `take`'s and `filter`'s own, and the errors of every kind.
const KINDS: &str = r#"
var out = [];
function srcOf(vals) {
  var i = 0;
  var s = { calls: [], next: function () { var j = i++; s.calls.push('n'); return j < vals.length ? { value: vals[j], done: false } : { done: true }; },
            return: function () { s.calls.push('r'); return {}; } };
  return s;
}
function catchName(f) { try { f(); return 'no throw'; } catch (e) { return e.name || String(e); } }
function drain(h) { var g = []; for (var k = 0; k < 50; k++) { var r = h.next(); if (r.done) break; g.push(r.value); } return g.join(); }
var P = Iterator.prototype;
var h, s, o, order, e;

if (PART === 'flat') {
s = srcOf([1]); h = P.flatMap.call(s, function () { return 'ab'; });
e = catchName(function () { h.next(); });
out.push('flatMap string: ' + e + ' ' + s.calls.join() + ' ' + h.next().done + ' ' + s.calls.join());
s = srcOf([1]); h = P.flatMap.call(s, function () { return new String('ab'); });
out.push('flatMap String object: ' + drain(h) + ' ' + s.calls.join());
s = srcOf([1, 2]);
h = P.flatMap.call(s, function () { var i = 0; return { next: function () { return i < 2 ? { value: 'x' + i++, done: false } : { done: true }; } }; });
out.push('flatMap plain iterator: ' + drain(h) + ' ' + s.calls.join());
[null, undefined, 5, true, Symbol()].forEach(function (bad, idx) {
  s = srcOf([1]); h = P.flatMap.call(s, function () { return bad; });
  out.push('flatMap primitive ' + idx + ': ' + catchName(function () { h.next(); }) + ' ' + s.calls.join());
});
s = srcOf([1]); h = P.flatMap.call(s, function () { var o = {}; o[Symbol.iterator] = function () { return 1; }; return o; });
out.push('flatMap iterator answers 1: ' + catchName(function () { h.next(); }) + ' ' + s.calls.join());
s = srcOf([1]); h = P.flatMap.call(s, function () { var o = {}; o[Symbol.iterator] = 5; return o; });
out.push('flatMap Symbol.iterator 5: ' + catchName(function () { h.next(); }) + ' ' + s.calls.join());
s = srcOf([1]); h = P.flatMap.call(s, function () { return { next: function () { throw new SyntaxError('i'); } }; });
out.push('flatMap inner next throws: ' + catchName(function () { h.next(); }) + ' ' + s.calls.join() + ' ' + h.next().done);
s = srcOf([1]); h = P.flatMap.call(s, function () { return { next: function () { return 5; } }; });
out.push('flatMap inner result 5: ' + catchName(function () { h.next(); }) + ' ' + s.calls.join());

function innerReturning(order, behaviour) {
  return function () { return { next: function () { return { value: 1, done: false }; }, return: function () { order.push('inner'); return behaviour(); } }; };
}
['ok', 'throws', 'answers 1'].forEach(function (mode) {
  order = []; o = srcOf([1, 2]); o.return = function () { order.push('outer'); return {}; };
  var behaviour = mode === 'ok' ? function () { return {}; } : mode === 'throws' ? function () { throw new SyntaxError('ir'); } : function () { return 1; };
  h = P.flatMap.call(o, innerReturning(order, behaviour));
  h.next();
  var res = catchName(function () { h.return(); });
  out.push('flatMap return, inner ' + mode + ': ' + res + ' ' + order.join() + ' ' + h.next().done);
});
order = []; o = srcOf([1, 2]); o.return = function () { order.push('outer'); throw new SyntaxError('or'); };
h = P.flatMap.call(o, innerReturning(order, function () { throw new RangeError('ir'); }));
h.next();
out.push('flatMap return, both throw: ' + catchName(function () { h.return(); }) + ' ' + order.join());

}
if (PART === 'mapper') {
['map', 'filter', 'flatMap'].forEach(function (kind) {
  s = srcOf([1, 2]); s.return = function () { s.calls.push('r'); throw new SyntaxError('ret'); };
  h = P[kind].call(s, function () { throw new RangeError('m'); });
  out.push('mapper throws, return throws ' + kind + ': ' + catchName(function () { h.next(); }) + ' ' + s.calls.join() + ' ' + h.next().done);
  s = srcOf([1, 2]); s.return = function () { s.calls.push('r'); return 7; };
  h = P[kind].call(s, function () { throw new RangeError('m'); });
  out.push('mapper throws, return answers 7 ' + kind + ': ' + catchName(function () { h.next(); }) + ' ' + s.calls.join());
});

}
var make = {
  map: function (s) { return P.map.call(s, function (v) { return v; }); },
  filter: function (s) { return P.filter.call(s, function () { return true; }); },
  take: function (s) { return P.take.call(s, 2); },
  drop: function (s) { return P.drop.call(s, 1); },
  flatMap: function (s) { return P.flatMap.call(s, function (v) { return [v]; }); }
};
MATRIX_KINDS.forEach(function (kind) {
  var calls = [];
  function mk(result) { return { next: function () { calls.push('n'); return result(); }, return: function () { calls.push('r'); return {}; } }; }
  var sources = {
    'next throws': function () { throw new SyntaxError('x'); },
    'result 5': function () { return 5; },
    'done throws': function () { return { get done() { throw new RangeError('d'); } }; },
    'value throws': function () { return { done: false, get value() { throw new EvalError('v'); } }; }
  };
  Object.keys(sources).forEach(function (label) {
    calls = [];
    var hh = make[kind](mk(sources[label]));
    var en = catchName(function () { hh.next(); });
    out.push(label + ' ' + kind + ': ' + en + ' ' + calls.join() + ' ' + hh.next().done + ' ' + calls.join());
  });
});

if (PART === 'take') {
s = srcOf([1, 2]); h = P.take.call(s, 0); var r0 = h.next();
out.push('take0 ' + r0.done + ' ' + r0.value + ' ' + s.calls.join() + ' ' + h.next().done + ' ' + s.calls.join());
s = srcOf([1, 2]); s.return = function () { s.calls.push('r'); throw new SyntaxError('t0'); }; h = P.take.call(s, 0);
out.push('take0 return throws: ' + catchName(function () { h.next(); }) + ' ' + s.calls.join() + ' ' + h.next().done + ' ' + s.calls.join());
s = srcOf([1, 2]); s.return = function () { s.calls.push('r'); return 5; }; h = P.take.call(s, 1); h.next();
out.push('take1 return answers 5: ' + catchName(function () { h.next(); }) + ' ' + s.calls.join());
s = srcOf([1, 2, 3]); out.push('take3 of 3: ' + drain(P.take.call(s, 3)) + ' ' + s.calls.join());
s = srcOf([1, 2, 3]); out.push('take5 of 3: ' + drain(P.take.call(s, 5)) + ' ' + s.calls.join());
s = srcOf([1, 2]); out.push('take Infinity of 2: ' + drain(P.take.call(s, Infinity)) + ' ' + s.calls.join());
s = srcOf([1, 2, 3]); out.push('take -0 of 3: ' + drain(P.take.call(s, -0)) + ' ' + s.calls.join());

}
if (PART === 'table') {
var table = [0, '', null, NaN, undefined, 0n, false, 'a', {}, 1, -0, Symbol(), 1n];
var idx = []; for (var q = 0; q < table.length; q++) idx.push(q);
out.push('filter ToBoolean: ' + drain(P.filter.call(srcOf(idx), function (v) { return table[v]; })));
}
out.join('\n');
"#;

fn kinds(part: &str, matrix_kinds: &[&str], want: &[String]) {
    let quoted: Vec<String> = matrix_kinds.iter().map(|k| format!("'{k}'")).collect();
    let script = format!(
        "var PART = '{part}'; var MATRIX_KINDS = [{}];{KINDS}",
        quoted.join(",")
    );
    let refs: Vec<&str> = want.iter().map(String::as_str).collect();
    assert_lines(&script, &refs);
}

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| l.to_string()).collect()
}

#[test]
fn flat_map_against_the_draft() {
    kinds(
        "flat",
        &[],
        &owned(&[
            "flatMap string: TypeError n,r true n,r",
            "flatMap String object: a,b n,n",
            "flatMap plain iterator: x0,x1,x0,x1 n,n,n",
            "flatMap primitive 0: TypeError n,r",
            "flatMap primitive 1: TypeError n,r",
            "flatMap primitive 2: TypeError n,r",
            "flatMap primitive 3: TypeError n,r",
            "flatMap primitive 4: TypeError n,r",
            "flatMap iterator answers 1: TypeError n,r",
            "flatMap Symbol.iterator 5: TypeError n,r",
            "flatMap inner next throws: SyntaxError n,r true",
            "flatMap inner result 5: TypeError n,r",
            "flatMap return, inner ok: no throw inner,outer true",
            "flatMap return, inner throws: SyntaxError inner,outer true",
            "flatMap return, inner answers 1: TypeError inner,outer true",
            "flatMap return, both throw: RangeError inner,outer",
        ]),
    );
}

#[test]
fn a_mapper_error_beats_an_error_of_return() {
    let mut want = Vec::new();
    for kind in ["map", "filter", "flatMap"] {
        want.push(format!(
            "mapper throws, return throws {kind}: RangeError n,r true"
        ));
        want.push(format!(
            "mapper throws, return answers 7 {kind}: RangeError n,r"
        ));
    }
    kinds("mapper", &[], &want);
}

fn source_errors(kinds_run: &[&str]) {
    let mut want = Vec::new();
    for kind in kinds_run {
        want.push(format!("next throws {kind}: SyntaxError n true n"));
        want.push(format!("result 5 {kind}: TypeError n true n"));
        want.push(format!("done throws {kind}: RangeError n true n"));
        let value_calls = if *kind == "drop" { "n,n" } else { "n" };
        want.push(format!(
            "value throws {kind}: EvalError {value_calls} true {value_calls}"
        ));
    }
    kinds("matrix", kinds_run, &want);
}

#[test]
fn a_failing_source_is_not_closed_map_filter_take() {
    source_errors(&["map", "filter", "take"]);
}

#[test]
fn a_failing_source_is_not_closed_drop_flat_map() {
    source_errors(&["drop", "flatMap"]);
}

#[test]
fn take_closes_once_and_never_steps_past_its_limit() {
    kinds(
        "take",
        &[],
        &owned(&[
            "take0 true undefined r true r",
            "take0 return throws: SyntaxError r true r",
            "take1 return answers 5: TypeError n,r",
            "take3 of 3: 1,2,3 n,n,n,r",
            "take5 of 3: 1,2,3 n,n,n,n",
            "take Infinity of 2: 1,2 n,n,n",
            "take -0 of 3:  r",
        ]),
    );
}

#[test]
fn filter_uses_to_boolean() {
    kinds("table", &[], &owned(&["filter ToBoolean: 7,8,9,11,12"]));
}

/// The skip loop of `drop` against IteratorStep.
const DROP_LOOP: &str = r#"
var out = [];
function catchName(f) { try { f(); return 'no throw'; } catch (e) { return e.name || String(e); } }
var P = Iterator.prototype;
var calls = [];
var s = { next: function () { calls.push('n'); return 5; }, return: function () { calls.push('r'); return {}; } };
var h = P.drop.call(s, 1);
out.push('drop result 5: ' + catchName(function () { h.next(); }) + ' ' + calls.join() + ' ' + h.next().done + ' ' + calls.join());
calls = [];
s = { next: function () { calls.push('n'); return { get done() { throw new RangeError('d'); } }; }, return: function () { calls.push('r'); return {}; } };
h = P.drop.call(s, 2);
out.push('drop done throws: ' + catchName(function () { h.next(); }) + ' ' + calls.join() + ' ' + h.next().done);
calls = [];
var i = 0, valueReads = 0, doneReads = 0;
s = { next: function () {
  i++;
  var r = {};
  Object.defineProperty(r, 'done', { get: function () { doneReads++; return i > 5; } });
  Object.defineProperty(r, 'value', { get: function () { valueReads++; return i; } });
  return r;
} };
h = P.drop.call(s, 2);
var a = h.next().value;
out.push('drop reads ' + a + ' value=' + valueReads + ' done=' + doneReads);
calls = [];
var same = { value: 7, done: false };
s = { next: function () { calls.push('n'); return same; } };
h = P.drop.call(s, 3);
out.push('drop same result: ' + [h.next().value, h.next().value, h.next().value].join() + ' ' + calls.length);
var seq = [{ value: 1, done: 0 }, { value: 2, done: '' }, { value: 3 }, { value: 4, done: 'x' }, { value: 5, done: false }];
var j = 0;
s = { next: function () { return seq[j++]; } };
var got = []; h = P.drop.call(s, 1); for (var k = 0; k < 9; k++) { var r = h.next(); if (r.done) break; got.push(r.value); }
out.push('drop truthiness: ' + got.join() + ' next calls=' + j);
calls = [];
s = { n: 0, next: function () { calls.push('n'); this.n++; return this.n > 3 ? { done: true } : { value: this.n, done: false }; }, return: function () { calls.push('r'); return {}; } };
h = P.drop.call(s, 0);
var z = []; for (;;) { var rz = h.next(); if (rz.done) break; z.push(rz.value); }
out.push('drop 0: ' + z.join() + ' ' + calls.join());
calls = [];
s = { n: 0, next: function () { calls.push('n'); this.n++; return this.n > 3 ? { done: true } : { value: this.n, done: false }; }, return: function () { calls.push('r'); return {}; } };
h = P.drop.call(s, 5);
out.push('drop 5 of 3: ' + h.next().done + ' ' + h.next().done + ' ' + calls.join());
calls = [];
s = { n: 0, next: function () { calls.push('n'); this.n++; return this.n > 3 ? { done: true } : { value: this.n, done: false }; }, return: function () { calls.push('r'); return {}; } };
h = P.drop.call(s, Infinity);
out.push('drop Infinity of 3: ' + h.next().done + ' ' + calls.join());
out.join('\n');
"#;

#[test]
fn drop_skip_loop_matches_iterator_step() {
    assert_lines(
        DROP_LOOP,
        &[
            "drop result 5: TypeError n true n",
            "drop done throws: RangeError n true",
            "drop reads 3 value=1 done=3",
            "drop same result: 7,7,7 6",
            "drop truthiness: 2,3 next calls=4",
            "drop 0: 1,2,3 n,n,n,n",
            "drop 5 of 3: true true n,n,n,n",
            "drop Infinity of 3: true n,n,n,n",
        ],
    );
}

/// Collections forced inside the callbacks, inside `return`, inside a getter and between steps.
const COLLECT: &str = r#"
var out = [];
function junk() { var a = []; for (var i = 0; i < JUNK; i++) a.push({ i: i }); return a.length; }
function cc() { gc(); gc(); junk(); gc(); }
function catchValue(f) { try { f(); return 'no throw'; } catch (e) { return e; } }
var P = Iterator.prototype;
function fresh() { return { next: function () { return { value: { k: [1, 2, 3] }, done: false }; } }; }
if (PART === 'values') {
out.push('map value alive: ' + P.map.call(fresh(), function (v) { cc(); return v.k.join('-'); }).next().value);
out.push('filter value alive: ' + P.filter.call(fresh(), function (v) { cc(); return true; }).next().value.k.join('-'));
}
if (PART.indexOf('getters:') === 0) {
var GK = PART.slice(8).split(',');
function gettered() {
  return { next: function () {
    cc();
    var r = {};
    Object.defineProperty(r, 'done', { get: function () { cc(); return false; } });
    Object.defineProperty(r, 'value', { get: function () { cc(); return { k: [4, 5] }; } });
    return r;
  } };
}
var viaGetters = {
  map: function () { return P.map.call(gettered(), function (v) { return v; }); },
  filter: function () { return P.filter.call(gettered(), function () { return true; }); },
  take: function () { return P.take.call(gettered(), 2); },
  drop: function () { return P.drop.call(gettered(), 1); },
  flatMap: function () { return P.flatMap.call(gettered(), function (v) { return [v]; }); }
};
Object.keys(viaGetters).filter(function (k) { return GK.indexOf(k) >= 0; }).forEach(function (kind) {
  var h = viaGetters[kind]();
  var v = h.next().value; cc(); var w = h.next().value;
  out.push('getters ' + kind + ': ' + v.k.join('-') + ' ' + w.k.join('-'));
});
}
if (PART === 'closing') {
function closing(extra) { return { next: function () { return { value: 1, done: false }; }, return: function () { cc(); if (extra) throw extra(); return {}; } }; }
['map', 'filter', 'flatMap'].forEach(function (kind) {
  var h = P[kind].call(closing(), function () { throw { tag: [1, 2, 3] }; });
  var e = catchValue(function () { h.next(); });
  out.push('mapper error survives return ' + kind + ': ' + e.tag.join('-'));
  h = P[kind].call(closing(function () { return new SyntaxError('ret'); }), function () { throw { tag: [4, 5, 6] }; });
  e = catchValue(function () { h.next(); });
  out.push('mapper error beats return error ' + kind + ': ' + e.tag.join('-'));
});
var e1 = catchValue(function () { P.take.call(closing(), { valueOf: function () { throw { tag: [7, 8] }; } }); });
out.push('limit error survives return: ' + e1.tag.join('-'));
var e2 = catchValue(function () { P.drop.call(closing(), NaN); });
out.push('RangeError survives return: ' + e2.name + ' ' + (e2.message.length > 0));
var e3 = catchValue(function () { P.map.call(closing(), 1); });
out.push('TypeError survives return: ' + e3.name);
}
if (PART === 'flat') {
var fm = P.flatMap.call({ next: function () { return { value: 1, done: false }; } }, function () {
  return { get [Symbol.iterator]() { cc(); return function () { return { next: function () { return { value: 'in', done: false }; } }; }; } };
});
out.push('flatMap mapped value alive: ' + fm.next().value);
var hh = P.flatMap.call(
  { n: 0, next: function () { this.n++; return this.n > 2 ? { done: true } : { value: this.n, done: false }; } },
  function (v) { return { [Symbol.iterator]: function () { var j = 0; return { next: function () { cc(); j++; return j > 2 ? { done: true } : { value: [v, j], done: false }; } }; } }; });
var seen = [];
for (var k = 0; k < 6; k++) { var r = hh.next(); if (r.done) break; cc(); seen.push(r.value.join('.')); }
out.push('flatMap inner between steps: ' + seen.join());
var tk = (function () { var n = 0; return P.take.call({ next: function () { n++; return { value: n, done: false }; } }, 3); })();
var dr = (function () { var n = 0; return P.drop.call({ next: function () { n++; return n > 4 ? { done: true } : { value: n, done: false }; } }, 1); })();
var fl = (function () { var n = 0; return P.filter.call({ next: function () { n++; return n > 4 ? { done: true } : { value: n, done: false }; } }, function (v) { return v % 2; }); })();
var trace = [];
for (var m = 0; m < 4; m++) { cc(); trace.push(tk.next().value + '/' + dr.next().value + '/' + fl.next().value); }
out.push('dropped iterators: ' + trace.join());
}
out.join('\n');
"#;

fn collecting(part: &str, want: &[&str]) {
    let junk = if cfg!(feature = "collect-every-safe-point") {
        2
    } else {
        40
    };
    assert_lines(
        &format!("var JUNK = {junk}; var PART = '{part}';{COLLECT}"),
        want,
    );
}

#[test]
fn a_value_alive_only_in_a_step_survives_a_collection() {
    collecting(
        "values",
        &["map value alive: 1-2-3", "filter value alive: 1-2-3"],
    );
}

#[test]
fn a_value_read_by_a_getter_survives_a_collection_map_filter() {
    collecting(
        "getters:map,filter",
        &["getters map: 4-5 4-5", "getters filter: 4-5 4-5"],
    );
}

#[test]
fn a_value_read_by_a_getter_survives_a_collection_take_drop_flat_map() {
    collecting(
        "getters:take,drop,flatMap",
        &[
            "getters take: 4-5 4-5",
            "getters drop: 4-5 4-5",
            "getters flatMap: 4-5 4-5",
        ],
    );
}

#[test]
fn an_error_alive_only_in_a_close_survives_a_collection() {
    collecting(
        "closing",
        &[
            "mapper error survives return map: 1-2-3",
            "mapper error beats return error map: 4-5-6",
            "mapper error survives return filter: 1-2-3",
            "mapper error beats return error filter: 4-5-6",
            "mapper error survives return flatMap: 1-2-3",
            "mapper error beats return error flatMap: 4-5-6",
            "limit error survives return: 7-8",
            "RangeError survives return: RangeError true",
            "TypeError survives return: TypeError",
        ],
    );
}

#[test]
fn inner_records_and_dropped_sources_survive_a_collection() {
    collecting(
        "flat",
        &[
            "flatMap mapped value alive: in",
            "flatMap inner between steps: 1.1,1.2,2.1,2.2",
            "dropped iterators: 1/2/1,2/3/3,3/4/undefined,undefined/undefined/undefined",
        ],
    );
}

/// The steps the entry `body` took in `agent`, which ends normally.
fn steps_of(agent: &mut Agent<TestHost>, realm_ref: &Realm, body: &str) -> u64 {
    let outcome = eval(agent, realm_ref, body);
    assert!(matches!(outcome, HostOutcome::Normal(_)), "{body}");
    agent.last_entry_steps().unwrap()
}

fn terminated_in(script_setup: &str, body: &str, termination: Termination) -> Agent<TestHost> {
    let mut few = limits();
    few.steps_per_entry = STEP_LIMIT;
    let (mut agent, realm_ref) = fresh(few);
    assert_eq!(
        eval_text(&mut agent, &realm_ref, script_setup),
        Outcome::Normal("\"ready\"".to_string())
    );
    assert_eq!(
        eval_text(&mut agent, &realm_ref, body),
        Outcome::Terminated(termination),
        "{body}"
    );
    assert_eq!(agent.last_entry_steps(), Ok(STEP_LIMIT), "{body}");
    assert_eq!(agent.state(), AgentState::Alive, "{body}");
    agent
}

const ENDLESS: &str = "var it = { next: function () { return { value: 1, done: false }; } };\n\
     var hostMade = Array.prototype.values.call({ length: 1e15 });\n\
     'ready';";

const ENDLESS_CASES: [(&str, &str); 9] = [
    (
        "filter script",
        "Iterator.prototype.filter.call(it, function () { return false; }).next();",
    ),
    (
        "filter host",
        "Iterator.prototype.filter.call(hostMade, function () { return false; }).next();",
    ),
    (
        "flatMap script",
        "Iterator.prototype.flatMap.call(it, function () { return []; }).next();",
    ),
    (
        "flatMap host",
        "Iterator.prototype.flatMap.call(hostMade, function () { return []; }).next();",
    ),
    (
        "drop host",
        "Iterator.prototype.drop.call(hostMade, 1e9).next();",
    ),
    (
        "drop Infinity",
        "Iterator.prototype.drop.call(it, Infinity).next();",
    ),
    (
        "take for-of",
        "for (var x of Iterator.prototype.take.call(it, 1e9)) {}",
    ),
    (
        "drop for-of",
        "for (var x of Iterator.prototype.drop.call(it, 1e9)) {}",
    ),
    (
        "flatMap endless inner",
        "for (var x of Iterator.prototype.flatMap.call(it, function () { return it; })) {}",
    ),
];

fn endless(range: std::ops::Range<usize>) {
    for (label, body) in &ENDLESS_CASES[range] {
        let _agent = terminated_in(ENDLESS, body, Termination::StepBudget);
        let _ = label;
    }
}

#[test]
fn an_endless_source_ends_in_the_step_budget_filter_and_flat_map() {
    endless(0..4);
}

#[test]
fn an_endless_source_ends_in_the_step_budget_drop() {
    endless(4..6);
}

#[test]
fn an_endless_source_ends_in_the_step_budget_for_of() {
    endless(6..9);
}

/// The source of the round tests: `it` answers the values 1 to `lim`, then done, and `n` counts
/// its calls; the callbacks are the same functions in the helper and in the loop written by hand.
const DRAINED: &str = "var n = 0; var lim = 0;\n\
     var it = { next: function () { n++; return n > lim ? { done: true } : { value: n, done: false }; } };\n\
     function cb(v, i) { return v; }\n\
     function no() { return false; }\n\
     function yes() { return true; }\n\
     function listed(v) { return [v]; }\n\
     function none() { return []; }\n";

/// The steps one round costs: `body` over `ROUND_VALUES` values, over twice that and over three
/// times that, each in its own entry of `agent` (which holds [`DRAINED`]). The cost is linear (the
/// steps of the second size over the first equal those of the third over the second) and a whole
/// number per round; the answer is the steps of one round, the difference of two sizes over the
/// rounds between them.
fn steps_per_round(agent: &mut Agent<TestHost>, realm_ref: &Realm, label: &str, body: &str) -> u64 {
    let mut cost = |values: u64| {
        let reset = format!("n = 0; lim = {values};");
        assert!(matches!(
            eval(agent, realm_ref, &reset),
            HostOutcome::Normal(_)
        ));
        steps_of(agent, realm_ref, body)
    };
    // The first entry of a body declares its globals; the three that count run after it.
    cost(1);
    let (one, two, three) = (
        cost(ROUND_VALUES),
        cost(2 * ROUND_VALUES),
        cost(3 * ROUND_VALUES),
    );
    assert_eq!(two - one, three - two, "{label}: {one} {two} {three}");
    assert_eq!(
        (two - one) % ROUND_VALUES,
        0,
        "{label}: {one} {two} {three}"
    );
    (two - one) / ROUND_VALUES
}

/// A round of the helper against the same round written by hand in script. `helper` drains the
/// helper made over `it`; `by_hand` drains a loop that calls `it.next` and the callback itself
/// (for `flatMap` also the inner iterator's `next`), so that both make the same calls and a
/// change of what a call, a property read or an object costs moves them together. What is left
/// between them is the difference of two things, each a named constant of the round:
///
/// - `charges`: the steps the helper charges that the loop does not, each a `charge_steps(1)` of
///   the code under test: the one `next` charges before each step (`helper.rs`) and the one
///   `step_*` charges at the top of each round or turn of its loop (`lazy.rs`);
/// - `loop_steps`: the steps the loop in script spends on its own (the jumps, the reads and
///   stores of its variables, the object it builds, the calls of its wrapper) that the helper
///   spends none of, read off the run.
///
/// A round that loses a charge, or gains one, fails the equality by one.
fn round(label: &str, helper: &str, by_hand: &str, charges: i64, loop_steps: i64) {
    let (mut agent, realm_ref) = fresh(limits());
    assert!(matches!(
        eval(&mut agent, &realm_ref, DRAINED),
        HostOutcome::Normal(_)
    ));
    let helped = steps_per_round(&mut agent, &realm_ref, label, helper) as i64;
    let handmade = steps_per_round(&mut agent, &realm_ref, label, by_hand) as i64;
    assert_eq!(
        helped - handmade,
        charges - loop_steps,
        "{label}: {helped} steps a round against {handmade} by hand, {charges} charges"
    );
}

/// `map`: one round is a call of `next`, which charges 1, and `step_map` charges 1.
const MAP_CHARGES: i64 = 2;
const MAP_LOOP_STEPS: i64 = 26;

#[test]
fn a_map_round_costs_the_script_loops_plus_its_two_charges() {
    round(
        "map",
        "var h = Iterator.prototype.map.call(it, cb); while (!h.next().done) {}",
        "var c = 0; var by = { next: function () { var r = it.next(); if (r.done) return r;\n\
         return { value: cb(r.value, c++), done: false }; } };\n\
         while (!by.next().done) {}",
        MAP_CHARGES,
        MAP_LOOP_STEPS,
    );
}

/// `filter` that rejects: the rounds run inside one call of `next`, and each turn of the loop of
/// `step_filter` charges 1.
const FILTER_REJECT_CHARGES: i64 = 1;
const FILTER_REJECT_LOOP_STEPS: i64 = 29;

#[test]
fn a_filter_round_that_rejects_costs_the_script_loops_plus_its_charge() {
    round(
        "filter rejecting",
        "var h = Iterator.prototype.filter.call(it, no); while (!h.next().done) {}",
        "var c = 0; for (;;) { var r = it.next(); if (r.done) break; if (no(r.value, c++)) break; }",
        FILTER_REJECT_CHARGES,
        FILTER_REJECT_LOOP_STEPS,
    );
}

/// `filter` that accepts: one round is a call of `next`, which charges 1, and a turn of
/// `step_filter`, which charges 1.
const FILTER_ACCEPT_CHARGES: i64 = 2;
const FILTER_ACCEPT_LOOP_STEPS: i64 = 29;

#[test]
fn a_filter_round_that_accepts_costs_the_script_loops_plus_its_two_charges() {
    round(
        "filter accepting",
        "var h = Iterator.prototype.filter.call(it, yes); while (!h.next().done) {}",
        "var c = 0; var by = { next: function () { for (;;) { var r = it.next(); if (r.done) return r;\n\
         if (yes(r.value, c++)) return { value: r.value, done: false }; } } };\n\
         while (!by.next().done) {}",
        FILTER_ACCEPT_CHARGES,
        FILTER_ACCEPT_LOOP_STEPS,
    );
}

/// `flatMap` over an empty inner iterator: the rounds run inside one call of `next`, and two turns
/// of the loop of `step_flat_map` for each outer value, each charging 1: the turn that reads the
/// outer value, calls the mapper and makes the inner iterator, and the turn whose inner `next`
/// ends it.
const FLAT_MAP_EMPTY_CHARGES: i64 = 2;
const FLAT_MAP_EMPTY_LOOP_STEPS: i64 = 43;

#[test]
fn a_flat_map_round_over_an_empty_inner_costs_the_script_loops_plus_its_two_charges() {
    round(
        "flatMap over empty",
        "var h = Iterator.prototype.flatMap.call(it, none); while (!h.next().done) {}",
        "var c = 0; for (;;) { var r = it.next(); if (r.done) break;\n\
         var inner = none(r.value, c++)[Symbol.iterator]();\n\
         if (!inner.next().done) break; }",
        FLAT_MAP_EMPTY_CHARGES,
        FLAT_MAP_EMPTY_LOOP_STEPS,
    );
}

/// `flatMap` over an inner iterator of one value: a call of `next` for each value, which charges
/// 1, and three turns of the loop of `step_flat_map`, each charging 1: the turn that reads the
/// outer value and makes the inner iterator, the turn that yields the inner value, and the turn
/// (inside the next call) whose inner `next` ends it.
const FLAT_MAP_ONE_CHARGES: i64 = 4;
const FLAT_MAP_ONE_LOOP_STEPS: i64 = 70;

#[test]
fn a_flat_map_round_over_one_inner_value_costs_the_script_loops_plus_its_four_charges() {
    round(
        "flatMap over one value",
        "var h = Iterator.prototype.flatMap.call(it, listed); while (!h.next().done) {}",
        "var c = 0; var inner = null; var by = { next: function () { for (;;) {\n\
         if (inner !== null) { var ir = inner.next(); if (!ir.done) return { value: ir.value, done: false };\n\
         inner = null; }\n\
         var r = it.next(); if (r.done) return r;\n\
         inner = listed(r.value, c++)[Symbol.iterator](); } } };\n\
         while (!by.next().done) {}",
        FLAT_MAP_ONE_CHARGES,
        FLAT_MAP_ONE_LOOP_STEPS,
    );
}

/// `take`: one round is a call of `next`, which charges 1, and `step_take` charges 1.
const TAKE_CHARGES: i64 = 2;
const TAKE_LOOP_STEPS: i64 = 28;

#[test]
fn a_take_round_costs_the_script_loops_plus_its_two_charges() {
    round(
        "take",
        "var h = Iterator.prototype.take.call(it, 1e9); while (!h.next().done) {}",
        "var left = 1e9; var by = { next: function () { if (left === 0) return { done: true }; left--;\n\
         var r = it.next(); if (r.done) return r; return { value: r.value, done: false }; } };\n\
         while (!by.next().done) {}",
        TAKE_CHARGES,
        TAKE_LOOP_STEPS,
    );
}

/// `drop` after its skips: one round is a call of `next`, which charges 1, and the final step of
/// `step_drop` charges 1.
const DROP_AFTER_CHARGES: i64 = 2;
const DROP_AFTER_LOOP_STEPS: i64 = 15;

#[test]
fn a_drop_round_after_the_skips_costs_the_script_loops_plus_its_two_charges() {
    round(
        "drop after its skips",
        "var h = Iterator.prototype.drop.call(it, 0); while (!h.next().done) {}",
        "var by = { next: function () { var r = it.next(); if (r.done) return r;\n\
         return { value: r.value, done: false }; } };\n\
         while (!by.next().done) {}",
        DROP_AFTER_CHARGES,
        DROP_AFTER_LOOP_STEPS,
    );
}

/// `drop`'s skips run inside one call of `next`: the skip loop of `step_drop` charges 1 for each
/// value it skips.
const DROP_SKIP_CHARGES: i64 = 1;
const DROP_SKIP_LOOP_STEPS: i64 = 13;

#[test]
fn a_drop_skip_costs_the_script_loops_plus_its_charge() {
    round(
        "drop skipping",
        "var h = Iterator.prototype.drop.call(it, 1e9); while (!h.next().done) {}",
        "for (;;) { var r = it.next(); if (r.done) break; }",
        DROP_SKIP_CHARGES,
        DROP_SKIP_LOOP_STEPS,
    );
}

/// `which` 0: terminations in the callbacks; 1 and 2: terminations in `return` of the underlying
/// iterator (the first three cases, the last two).
fn host_280(which: usize) {
    let setup = "var calls = 0; var inner_calls = 0;\n\
         var it = { next: function () { return { value: 1, done: false }; },\n\
                    return: function () { calls++; RETURN_BODY return {}; } };\n\
         'ready';";
    // A termination in the predicate of `filter` and in the mapper of `flatMap`.
    for (label, make) in [
        (
            "filter predicate",
            "var h = Iterator.prototype.filter.call(it, function () { for (;;) {} });",
        ),
        (
            "flatMap mapper",
            "var h = Iterator.prototype.flatMap.call(it, function () { for (;;) {} });",
        ),
        (
            "flatMap inner next",
            "var h = Iterator.prototype.flatMap.call(it, function () { return { next: function () { for (;;) {} }, return: function () { inner_calls++; return {}; } }; });",
        ),
    ]
    .into_iter()
    .take(if which == 0 { 3 } else { 0 })
    {
        let source = setup.replace("RETURN_BODY ", "");
        let mut few = limits();
        few.steps_per_entry = STEP_LIMIT;
        let (mut agent, realm_ref) = fresh(few);
        assert_eq!(
            eval_text(&mut agent, &realm_ref, &source),
            Outcome::Normal("\"ready\"".to_string())
        );
        assert_eq!(
            eval_text(&mut agent, &realm_ref, &format!("{make} 'made';")),
            Outcome::Normal("\"made\"".to_string()),
            "{label}"
        );
        assert_eq!(
            eval_text(&mut agent, &realm_ref, "h.next();"),
            Outcome::Terminated(Termination::StepBudget),
            "{label}"
        );
        agent.collect().unwrap();
        assert_eq!(agent.state(), AgentState::Alive, "{label}");
        assert_eq!(
            eval_text(
                &mut agent,
                &realm_ref,
                "[h.next().done, h.return().done, calls, inner_calls].join();"
            ),
            Outcome::Normal("\"true,true,0,0\"".to_string()),
            "{label}"
        );
    }
    // A termination inside `return` of the underlying iterator: it ran once and never again.
    for (label, make, trigger) in [
        (
            "map return()",
            "var h = Iterator.prototype.map.call(it, function (v) { return v; }); h.next();",
            "h.return();",
        ),
        (
            "take(0) next()",
            "var h = Iterator.prototype.take.call(it, 0);",
            "h.next();",
        ),
        (
            "take(1) second next()",
            "var h = Iterator.prototype.take.call(it, 1); h.next();",
            "h.next();",
        ),
        (
            "validation closes",
            "var h = 0;",
            "Iterator.prototype.take.call(it, NaN);",
        ),
        (
            "flatMap return()",
            "var h = Iterator.prototype.flatMap.call(it, function () { return { next: function () { return { value: 1, done: false }; }, return: function () { inner_calls++; return {}; } }; }); h.next();",
            "h.return();",
        ),
    ]
    .into_iter()
    .skip(if which == 2 { 3 } else { 0 })
    .take(match which {
        0 => 0,
        1 => 3,
        _ => 2,
    })
    {
        let source = setup.replace("RETURN_BODY", "for (;;) {}");
        let mut few = limits();
        few.steps_per_entry = STEP_LIMIT;
        let (mut agent, realm_ref) = fresh(few);
        assert_eq!(
            eval_text(&mut agent, &realm_ref, &source),
            Outcome::Normal("\"ready\"".to_string())
        );
        assert_eq!(
            eval_text(&mut agent, &realm_ref, &format!("{make} 'made';")),
            Outcome::Normal("\"made\"".to_string()),
            "{label}"
        );
        assert_eq!(
            eval_text(&mut agent, &realm_ref, trigger),
            Outcome::Terminated(Termination::StepBudget),
            "{label}"
        );
        agent.collect().unwrap();
        assert_eq!(agent.state(), AgentState::Alive, "{label}");
        let after = if label == "validation closes" {
            "[calls, inner_calls].join();"
        } else {
            "[h.next().done, h.return().done, calls, inner_calls].join();"
        };
        let want = match label {
            "validation closes" => "\"1,0\"",
            "flatMap return()" => "\"true,true,1,1\"",
            _ => "\"true,true,1,0\"",
        };
        assert_eq!(
            eval_text(&mut agent, &realm_ref, after),
            Outcome::Normal(want.to_string()),
            "{label}"
        );
    }
}

#[test]
fn host_280_in_the_predicate_and_the_mapper() {
    host_280(0);
}

#[test]
fn host_280_in_return_of_the_underlying_iterator_map_and_take() {
    host_280(1);
}

#[test]
fn host_280_in_return_of_the_underlying_iterator_validation_and_flat_map() {
    host_280(2);
}

const CHAIN: u64 = if cfg!(feature = "collect-every-safe-point") {
    15
} else {
    800
};

fn chain_script(n: u64) -> String {
    format!(
        "(function () {{ var it = {{ next: function () {{ return {{ done: true }}; }} }};\n\
         for (var i = 0; i < {n}; i++) it = Iterator.prototype.map.call(it, function (v) {{ return v; }});\n\
         return 0; }})();"
    )
}

#[test]
fn a_chain_made_in_a_loop_is_given_back() {
    let (mut agent, realm_ref) = fresh(limits());
    for _ in 0..2 {
        assert!(matches!(
            eval(&mut agent, &realm_ref, &chain_script(CHAIN)),
            HostOutcome::Normal(_)
        ));
        agent.collect().unwrap();
    }
    let before = agent.heap_bytes().unwrap();
    assert!(matches!(
        eval(&mut agent, &realm_ref, &chain_script(CHAIN)),
        HostOutcome::Normal(_)
    ));
    let during = agent.heap_bytes().unwrap();
    if !cfg!(feature = "collect-every-safe-point") {
        assert!(during > before, "the chain was charged: {before} {during}");
    }
    agent.collect().unwrap();
    assert_eq!(agent.heap_bytes().unwrap(), before);

    let mut tight = limits();
    tight.memory_bytes = before
        + if cfg!(feature = "collect-every-safe-point") {
            25_000
        } else {
            400_000
        };
    let (mut agent, realm_ref) = fresh(tight);
    let script = "var it = { next: function () { return { done: true }; } };\n\
         for (;;) it = Iterator.prototype.map.call(it, function (v) { return v; });";
    assert_eq!(
        eval_text(&mut agent, &realm_ref, script),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The heap after a collection returns to its reading for each shape of loop: a chain of
/// helpers, helpers over fresh sources, closures and objects alone, and the same loop run twice.
fn heap_loop(index: usize) {
    let all = [
        (
            "closures only",
            format!(
                "(function () {{ var it; for (var i = 0; i < {CHAIN}; i++) it = {{ next: function () {{ return {{ done: true }}; }}, f: function (v) {{ return v; }} }}; return 0; }})();"
            ),
        ),
        ("chain", chain_script(CHAIN)),
        (
            "fresh sources",
            format!(
                "(function () {{ var h; for (var i = 0; i < {CHAIN}; i++) h = Iterator.prototype.map.call({{ next: function () {{ return {{ done: true }}; }} }}, function (v) {{ return v; }}); return 0; }})();"
            ),
        ),
        (
            "stepped chain",
            format!(
                "(function () {{ var it = {{ next: function () {{ return {{ done: true }}; }} }}; for (var i = 0; i < 20; i++) it = Iterator.prototype.map.call(it, function (v) {{ return v; }}); it.next(); return 0; }})();"
            ),
        ),
        (
            "take chain",
            format!(
                "(function () {{ var it = {{ next: function () {{ return {{ done: true }}; }} }}; for (var i = 0; i < {CHAIN}; i++) it = Iterator.prototype.take.call(it, 5); return 0; }})();"
            ),
        ),
        (
            "flatMap chain",
            format!(
                "(function () {{ var it = {{ next: function () {{ return {{ done: true }}; }} }}; for (var i = 0; i < {CHAIN}; i++) it = Iterator.prototype.flatMap.call(it, function (v) {{ return []; }}); return 0; }})();"
            ),
        ),
    ];
    let loops = &all[index..=index];
    let (mut agent, realm_ref) = fresh(limits());
    // The heap keeps the high-water mark of its tables, whatever the script: two runs with a
    // collection after each bring it to the reading a third run is compared with.
    for _ in 0..2 {
        for (label, script) in loops {
            assert_eq!(
                eval_text(&mut agent, &realm_ref, script),
                Outcome::Normal("0".to_string()),
                "{label}"
            );
        }
        agent.collect().unwrap();
    }
    let before = agent.heap_bytes().unwrap();
    let mut readings = Vec::new();
    for (label, script) in loops {
        assert_eq!(
            eval_text(&mut agent, &realm_ref, script),
            Outcome::Normal("0".to_string()),
            "{label}"
        );
        agent.collect().unwrap();
        readings.push(format!(
            "{label}: {}",
            agent.heap_bytes().unwrap() as i64 - before as i64
        ));
    }
    assert!(
        readings.iter().all(|r| r.ends_with(": 0")),
        "growth after a collection: {readings:?}"
    );
}

#[test]
fn heap_after_closures_alone() {
    heap_loop(0);
}

#[test]
fn heap_after_a_chain_of_maps() {
    heap_loop(1);
}

#[test]
fn heap_after_helpers_over_fresh_sources() {
    heap_loop(2);
}

#[test]
fn heap_after_a_stepped_chain() {
    heap_loop(3);
}

#[test]
fn heap_after_a_chain_of_takes() {
    heap_loop(4);
}

#[test]
fn heap_after_a_chain_of_flat_maps() {
    heap_loop(5);
}

/// `f` calls itself through the callback of `method` until the re-entry limit: the callbacks of
/// the helpers are calls from Rust, re-entries. In the collect mode the depth is
/// [`BUILTINS_REENTRY`].
fn reach_through_callback(method: &str) {
    reach_through(
        &format!(
            "Iterator.prototype.{method}.call({{ next: function () {{ return {{ value: 1, done: false }}; }} }}, f).next()"
        ),
        BUILTINS_REENTRY,
    );
}

/// The re-entry of the mapper of `map`, on seven eighths of `min_stack_bytes()` in a child
/// process.
#[test]
fn map_mapper_re_enters_on_the_promised_stack() {
    fn body() {
        reach_through_callback("map");
    }
    let stack = stack_with_room(stack_limits(BUILTINS_REENTRY));
    on_bounded_stack(
        test_path!("map_mapper_re_enters_on_the_promised_stack"),
        stack,
        body,
    )
    .unwrap();
}

/// The re-entry of the predicate of `filter`, on the promised stack.
#[test]
fn filter_predicate_re_enters_on_the_promised_stack() {
    fn body() {
        reach_through_callback("filter");
    }
    let stack = stack_with_room(stack_limits(BUILTINS_REENTRY));
    on_bounded_stack(
        test_path!("filter_predicate_re_enters_on_the_promised_stack"),
        stack,
        body,
    )
    .unwrap();
}

/// The re-entry of the mapper of `flatMap`, on the promised stack.
#[test]
fn flat_map_mapper_re_enters_on_the_promised_stack() {
    fn body() {
        reach_through_callback("flatMap");
    }
    let stack = stack_with_room(stack_limits(BUILTINS_REENTRY));
    on_bounded_stack(
        test_path!("flat_map_mapper_re_enters_on_the_promised_stack"),
        stack,
        body,
    )
    .unwrap();
}

/// A chain of helpers deeper than the re-entry limit (twice [`BUILTINS_REENTRY`]: 2,000 in the
/// default mode, 100 with a collection at every safe point) answers a `RangeError` at its first
/// `next`: each helper's `next` calls the `next` of the helper under it from Rust, on seven
/// eighths of `min_stack_bytes()` in a child process. The same depth runs in both modes.
#[test]
fn a_chain_deeper_than_the_re_entry_limit_answers_an_error_on_the_promised_stack() {
    fn body() {
        let depth = 2 * BUILTINS_REENTRY;
        let script = format!(
            "var it = {{ next: function () {{ return {{ value: 1, done: false }}; }} }};\n\
             for (var i = 0; i < {depth}; i++) it = Iterator.prototype.map.call(it, function (v) {{ return v; }});\n\
             var name = 'none'; try {{ it.next(); }} catch (e) {{ name = e.name; }} name;"
        );
        let (mut agent, realm_ref) = stack_agent(BUILTINS_REENTRY);
        assert_eq!(
            eval_text(&mut agent, &realm_ref, &script),
            Outcome::Normal("\"RangeError\"".to_string())
        );
    }
    let stack = stack_with_room(stack_limits(BUILTINS_REENTRY));
    on_bounded_stack(
        test_path!("a_chain_deeper_than_the_re_entry_limit_answers_an_error_on_the_promised_stack"),
        stack,
        body,
    )
    .unwrap();
}

/// `flatMap` lets go of an inner iterator when it ends, before it asks the outer iterator for its
/// next value (`innerAlive` is false from then on): a `WeakRef` to the first inner iterator, made
/// by the mapper in the first entry, reads `undefined` after a collection inside the `next` of
/// the outer iterator in the second entry, where the helper has finished the inner iterator and
/// has not yet made another. The state of the helper is the only thing that held it; a state
/// that kept the finished record until the next write would answer the iterator. A microtask
/// checkpoint between the entries empties the agent's kept list (a `WeakRef` keeps its target
/// until then), and a `WeakRef` to an object nothing holds is the control that it did.
#[test]
fn flat_map_lets_go_of_an_inner_iterator_that_ended_before_it_asks_the_outer_one() {
    let (mut agent, realm_ref) = fresh(limits());
    let setup = "var wr = null, seen = 'unset', control = new WeakRef({}), controlSeen = 'unset';\n\
         function innerOf(v) {\n\
           var n = 0;\n\
           return { next: function () { n++; return n > 1 ? { done: true } : { value: v, done: false }; } };\n\
         }\n\
         function wrap(v) { var inner = innerOf(v); wr = new WeakRef(inner); return inner; }\n\
         var h = (function () {\n\
           var i = 0;\n\
           var outer = { next: function () {\n\
             i++;\n\
             if (i === 2) { gc(); gc(); seen = wr.deref() === undefined ? 'released' : 'held'; controlSeen = control.deref() === undefined ? 'released' : 'held'; }\n\
             return i > 2 ? { done: true } : { value: i, done: false };\n\
           } };\n\
           return Iterator.prototype.flatMap.call(outer, wrap);\n\
         })();\n\
         'ready';";
    assert_eq!(
        eval_text(&mut agent, &realm_ref, setup),
        Outcome::Normal("\"ready\"".to_string())
    );
    agent.perform_microtask_checkpoint().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm_ref, "h.next().value;"),
        Outcome::Normal("1".to_string())
    );
    agent.perform_microtask_checkpoint().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm_ref, "h.next().value;"),
        Outcome::Normal("2".to_string())
    );
    assert_eq!(
        eval_text(&mut agent, &realm_ref, "controlSeen;"),
        Outcome::Normal("\"released\"".to_string()),
        "a WeakRef to an object nothing holds is released across entries"
    );
    assert_eq!(
        eval_text(&mut agent, &realm_ref, "seen;"),
        Outcome::Normal("\"released\"".to_string())
    );
}
