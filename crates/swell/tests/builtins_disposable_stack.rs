//! `DisposableStack` (`#sec-disposablestack-objects`), written by `story:disposable-stack`:
//! HOST-281 by its name, the charge of a stack's resource list and box to the step and memory
//! budgets, the values a stack holds across a collection and across every call into script, the
//! surface, the steps of each method in the draft's order, the errors of a disposal and the realm
//! of a stack made by `move`. The behaviour of each clause is also held by the test262 part of the
//! story. Run also with the feature `collect-every-safe-point`, where the loops take smaller
//! counts: a collection at every safe point walks the whole realm after each instruction. The
//! scripts of the checks are strict and report a list of failed checks, so that a red test names
//! its check.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, global, limits, object, realm};
use support::script::{Outcome, define_function, eval, eval_text};
use swell::{
    Agent, AgentState, Completion, Cx, HostCall, Limits, Outcome as HostOutcome, PropertyKey,
    Realm, Termination, Value,
};

/// Whether the build collects at every safe point.
const COLLECT: bool = cfg!(feature = "collect-every-safe-point");

/// Resources the walk of the memory test adds: 5,000; 400 with the feature
/// `collect-every-safe-point`.
const RESOURCES: u64 = if COLLECT { 400 } else { 5_000 };

/// Resources the control disposes: 200 (the list grows from 16 to 256 by doubling); 20 with the
/// feature (the list still grows once, from 16 to 32).
const CONTROL: u64 = if COLLECT { 20 } else { 200 };

/// The steps per entry of the step test: the loop of `defer` calls spends them: 5,000; 300 with
/// the feature.
const STEP_LIMIT: u64 = if COLLECT { 300 } else { 5_000 };

/// The bytes above the realm's reading the memory budget of the memory test allows: 256 KiB (the
/// array of 5,000 functions takes a third of it, the list of 5,000 resources needs more than
/// the rest); 24 KiB with the feature (the array of 400 takes a quarter, the list of 400 needs
/// more than the rest).
const BUDGET_ROOM: u64 = if COLLECT { 24 * 1024 } else { 256 * 1024 };

/// The steps per entry of the step form of HOST-281: the loop that never ends spends them: 5,000;
/// 1,000 with the feature.
const STEPS: u64 = if COLLECT { 1_000 } else { 5_000 };

/// Bytes above the realm's reading that the memory budget of the fill by `use` and of the
/// memory form of HOST-281 allows.
const FILL_ROOM: u64 = if COLLECT { 24 * 1024 } else { 64 * 1024 };

/// Iterations of the loops whose steps the step test reads: 100; 40 with the feature.
const LOOP: i64 = if COLLECT { 40 } else { 100 };

/// The prelude of the checked scripts: strict, `thr` answers the name of what `f` throws (or
/// `none`), `churn` allocates, and `ok`/`eq` count and collect the failed checks.
const PRELUDE: &str = r##""use strict";
var fails = [], count = 0;
function thr(f) {
  try { f(); return 'none'; } catch (x) {
    return (x !== null && typeof x === 'object') ? x.name : 'value:' + String(x);
  }
}
function churn() { var a = []; for (var k = 0; k < 20; k++) a.push({ k: k, t: [k] }); return a.length; }
function ok(name, cond) { count++; if (!cond) fails.push(name); }
function eq(name, a, b) { count++; if (a !== b) fails.push(name + ': ' + String(a) + ' !== ' + String(b)); }
function desc(o, k) {
  var d = Object.getOwnPropertyDescriptor(o, k);
  return d ? [d.writable, d.enumerable, d.configurable].join() : 'none';
}
"##;

/// The host function `gcNow`: asks for a collection (`Cx::request_collection`), the way the
/// test262 host's `$262.gc` does.
fn gc_now(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

/// A fresh agent with `limits`, a realm and the global function `gcNow`.
fn world(limits: Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "gcNow", 0, gc_now, false);
    (agent, realm)
}

/// The script `source` answers the text `expected` (a Boolean as `true`, a Number as its text).
fn says(agent: &mut Agent<TestHost>, realm: &Realm, source: &str, expected: &str) {
    assert_eq!(
        eval_text(agent, realm, source),
        Outcome::Normal(expected.to_string()),
        "{source}"
    );
}

/// The script `source` runs to a normal completion.
fn run(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) {
    match eval(agent, realm, source) {
        HostOutcome::Normal(_) => {}
        other => panic!("{source}: {other:?}"),
    }
}

/// A collection that answers normally.
fn collect(agent: &mut Agent<TestHost>) {
    match agent.collect().unwrap() {
        HostOutcome::Normal(_) => {}
        other => panic!("the collection answered {other:?}"),
    }
}

/// `heap_bytes()`.
fn bytes(agent: &Agent<TestHost>) -> u64 {
    agent.heap_bytes().unwrap()
}
/// `source` answers the text `expected`.
fn says_str(agent: &mut Agent<TestHost>, realm: &Realm, source: &str, expected: &str) {
    assert_eq!(
        eval_text(agent, realm, source),
        Outcome::Normal(format!("\"{expected}\"")),
        "{source}"
    );
}

/// `source` (after the prelude) ends with `[fails]count`, with no failed check and at least
/// `least` checks made.
fn checked(source: &str, least: u32) {
    let (mut agent, realm) = world(limits());
    let script = format!("{PRELUDE}{source}\n'[' + fails.join(' | ') + ']' + count;");
    match eval_text(&mut agent, &realm, &script) {
        Outcome::Normal(text) => {
            let text = text.trim_matches('"').to_string();
            assert!(text.starts_with("[]"), "failed checks: {text}");
            let made: u32 = text[2..].parse().unwrap();
            assert!(made >= least, "only {made} checks were made");
        }
        other => panic!("{other:?}"),
    }
}

thread_local! {
    /// How many times the host function `tick` ran on this thread.
    static TICKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The host function `tick`: counts its calls; it spends no step and allocates nothing.
fn tick(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    TICKS.with(|ticks| ticks.set(ticks.get() + 1));
    Ok(Value::Undefined)
}

/// HOST-281: a termination inside `DisposableStack.prototype.dispose`, or inside a dispose
/// method that it calls, ends the call with that termination and runs no further dispose method
/// and no other script. Two forms, each with a termination that the next method could run past.
///
/// The memory budget does not stay: it refuses an allocation and no later call that allocates
/// nothing, so a method that ran after it would run. The first method to run allocates until the
/// budget ends the entry; the two host functions registered before it count their calls and must
/// not have run.
///
/// The step budget stays used up for the entry, so a later method could not run an instruction
/// anyway: its form checks that the entry ends in `StepBudget`, that a second entry finds none
/// of the other methods run, and that `state()` reads what any other termination leaves.
///
/// The memory budget is the room of a probe that made the same stack and parsed the call of
/// `dispose` (`support::host::realm_room`) plus `FILL_ROOM`: the stack, its functions and the
/// parse grow an arena once where the realm leaves it full.
#[test]
fn host_281_a_termination_in_a_stack_dispose_runs_no_further_method() {
    const SETUP: &str = "var s = new DisposableStack(); s.defer(tick); s.defer(tick); \
         s.defer(function () { var big = []; for (;;) big.push({ k: big.length }); }); 'x'";
    const DISPOSE: &str = "s.dispose();";
    let probe = support::host::realm_room(|agent, realm| {
        define_function(agent, realm, "gcNow", 0, gc_now, false);
        define_function(agent, realm, "tick", 0, tick, false);
        says_str(agent, realm, SETUP, "x");
        support::script::parse(agent, realm, DISPOSE);
    })
    .bytes;
    let (mut agent, realm) = world(Limits {
        memory_bytes: probe + FILL_ROOM,
        ..limits()
    });
    define_function(&mut agent, &realm, "tick", 0, tick, false);
    TICKS.with(|ticks| ticks.set(0));
    says_str(&mut agent, &realm, SETUP, "x");
    match eval(&mut agent, &realm, DISPOSE) {
        HostOutcome::Terminated(Termination::MemoryBudget) => {}
        other => panic!("the dispose answered {other:?}"),
    }
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(TICKS.with(std::cell::Cell::get), 0, "a later method ran");

    let (mut agent, realm) = world(Limits {
        steps_per_entry: STEPS,
        ..limits()
    });
    says(
        &mut agent,
        &realm,
        "var a = 0, b = 0, s = new DisposableStack(); \
         s.defer(function () { a++; }); \
         s.defer(function () { b++; }); \
         s.defer(function () { for (;;) {} }); 0",
        "0",
    );
    match eval(&mut agent, &realm, "s.dispose();") {
        HostOutcome::Terminated(Termination::StepBudget) => {}
        other => panic!("the dispose answered {other:?}"),
    }
    assert_eq!(agent.state(), AgentState::Alive);
    says(
        &mut agent,
        &realm,
        "[a, b, s.disposed].join()",
        "\"0,0,true\"",
    );
}

/// The resource list of a stack is charged to the budgets. With `steps_per_entry` at
/// `STEP_LIMIT`, a loop of `defer` calls ends in `StepBudget`. With `memory_bytes` `BUDGET_ROOM`
/// above the realm's reading, `RESOURCES` calls of `defer` (made by `forEach` of an array of the
/// same function, so that the script spends no instruction on them) end in `MemoryBudget`, the
/// list refused a growth it needs, while the same walk of the array with a builtin that adds
/// nothing ends normally in the same room: the array and the walk fit, the list does not. The
/// agent stays `Alive` and the heap reads within its budget.
#[test]
fn many_resources_are_charged_to_the_step_and_memory_budgets() {
    let (mut agent, realm) = world(Limits {
        steps_per_entry: STEP_LIMIT,
        ..limits()
    });
    run(
        &mut agent,
        &realm,
        "var f = function () {}, s = new DisposableStack(), n = 0; 0",
    );
    match eval(
        &mut agent,
        &realm,
        &format!("for (; n < {RESOURCES}; n++) s.defer(f); 0"),
    ) {
        HostOutcome::Terminated(Termination::StepBudget) => {}
        other => panic!("the loop answered {other:?}"),
    }
    assert_eq!(agent.state(), AgentState::Alive);

    // The base is the room of a probe that ran the same setup and walk, parsed the walk that
    // defers and then let the array go (`support::host::realm_room`): they grow an arena once
    // where the realm leaves it full, and the array's share stays in `BUDGET_ROOM` as before.
    let setup = format!(
        "var f = function () {{}}, s = new DisposableStack(), \
         fns = new Array({RESOURCES}).fill(f); 0"
    );
    const DEFER: &str = "fns.forEach(s.defer, s); 0";
    let probe = support::host::realm_room(|agent, realm| {
        define_function(agent, realm, "gcNow", 0, gc_now, false);
        run(agent, realm, &setup);
        run(agent, realm, "fns.forEach(Boolean); 0");
        support::script::parse(agent, realm, DEFER);
        run(agent, realm, "fns = null; 0");
    })
    .bytes;
    let (mut agent, realm) = world(Limits {
        memory_bytes: probe + BUDGET_ROOM,
        ..limits()
    });
    run(&mut agent, &realm, &setup);
    run(&mut agent, &realm, "fns.forEach(Boolean); 0");
    match eval(&mut agent, &realm, DEFER) {
        HostOutcome::Terminated(Termination::MemoryBudget) => {}
        other => panic!("the walk answered {other:?}"),
    }
    assert_eq!(agent.state(), AgentState::Alive);
    // The refused growth charged nothing: the heap reads within its budget, and the list that
    // grew before the refusal is charged.
    let held = bytes(&agent);
    assert!(held <= probe + BUDGET_ROOM, "{held} over the budget");
    assert!(
        held > probe + BUDGET_ROOM / 2,
        "the list grew before the refusal: {held} after {probe}"
    );
}

/// With room for the budgets, `CONTROL` resources are all disposed, the last registered first,
/// and the list's room is given back when the stack is disposed and when an undisposed stack is
/// collected.
///
/// The readings are `live_bytes()` after a collection: the records of a step may take the last
/// free slot of an arena the realm leaves full and grow it once (by 57,344 bytes at 4 host
/// functions of `task test-realm-sizes`), and the arenas keep their capacity; a list's charge
/// left behind is in the live reading. The whole runs six times in one agent, and `heap_bytes()`
/// after a collection is the same after the third run and the sixth
/// (`support::host::assert_the_runs_reuse_their_slots`).
#[test]
fn a_stack_disposes_in_reverse_order_and_gives_its_room_back() {
    let (mut agent, realm) = world(limits());
    support::host::assert_the_runs_reuse_their_slots(&mut agent, "the stacks", |agent| {
        dispose_and_give_back(agent, &realm);
    });
}

/// One run of [`a_stack_disposes_in_reverse_order_and_gives_its_room_back`]: its globals made
/// afresh, the stack filled and disposed, then a stack left undisposed and collected.
fn dispose_and_give_back(agent: &mut Agent<TestHost>, realm: &Realm) {
    let live = |agent: &mut Agent<TestHost>| {
        collect(agent);
        agent.live_bytes().unwrap()
    };
    run(
        agent,
        realm,
        &format!(
            "var seen = 0, bad = 0, expect = {last}, s = new DisposableStack(), t, n = 0, \
             check = function (i) {{ if (i !== expect) bad++; expect--; seen++; }}; 0",
            last = CONTROL - 1
        ),
    );
    let base = live(agent);
    run(
        agent,
        realm,
        &format!("for (; n < {CONTROL}; n++) s.adopt(n, check); 0"),
    );
    says(agent, realm, "[seen, s.disposed].join()", "\"0,false\"");
    let filled = live(agent);
    assert!(filled > base, "the list is charged: {filled} after {base}");
    says(agent, realm, "s.dispose()", "undefined");
    says(
        agent,
        realm,
        "[seen, bad, s.disposed].join()",
        &format!("\"{CONTROL},0,true\""),
    );
    assert_eq!(live(agent), base, "disposing gives the room back");

    // An undisposed stack that nothing reaches is freed with its list, and no method runs.
    run(
        agent,
        realm,
        &format!(
            "t = new DisposableStack(); \
             for (n = 0; n < {CONTROL}; n++) t.adopt(n, check); t = undefined; 0"
        ),
    );
    collect(agent);
    assert_eq!(live(agent), base, "collecting gives the room back");
    says(agent, realm, &format!("seen === {CONTROL}"), "true");
}

/// A stack keeps every value its list holds: resources only the stack reaches survive
/// `collect()` and the collections inside the calls of the methods, and `dispose()` calls every
/// method with its value, read through a log. The values are an object of `use` with its method,
/// the callback and the value of `adopt`, and a closure of `defer`; the `dispose` methods ask
/// for collections of their own, and the getter of the method of `use` asks for one before
/// the resource is added. `move()` leaves the old stack disposed and empty without calling a
/// method; the new one keeps the values across a collection too.
#[test]
fn a_stack_keeps_its_resources_across_collect() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var log = [], s = new DisposableStack(), t; \
         (function () { \
           s.use({ tag: 'u', get [Symbol.dispose]() { gcNow(); \
             return function () { gcNow(); log.push('use:' + this.tag); }; } }); \
           s.adopt({ tag: 'a' }, function (v) { gcNow(); log.push('adopt:' + v.tag); }); \
           s.defer(function () { gcNow(); log.push('defer'); }); \
           s.use(null); s.use(undefined); \
         })(); 0",
    );
    collect(&mut agent);
    collect(&mut agent);
    says(
        &mut agent,
        &realm,
        "log.length + ',' + s.disposed",
        "\"0,false\"",
    );
    run(&mut agent, &realm, "t = s.move(); 0");
    says(
        &mut agent,
        &realm,
        "[log.length, s.disposed, t.disposed, s.dispose(), log.length].join()",
        "\"0,true,false,,0\"",
    );
    collect(&mut agent);
    collect(&mut agent);
    says(
        &mut agent,
        &realm,
        "t.dispose(); log.join()",
        "\"defer,adopt:a,use:u\"",
    );
    says(
        &mut agent,
        &realm,
        "[t.disposed, t.dispose(), log.length].join()",
        "\"true,,3\"",
    );
}

/// Resources that nothing but the stack reaches (objects made inside a function that has
/// returned), added by `use`, `adopt` (value and callback) and `defer`; the method that runs
/// first and every later one force a collection and allocate before they read what they hold.
#[test]
fn values_held_only_by_a_disposing_stack_survive_collections() {
    let (mut agent, realm) = world(limits());
    let setup = format!(
        "{PRELUDE}
var log = [], s = new DisposableStack();
function mk(i) {{ return {{ v: 'v' + i, w: [i, i * 2] }}; }}
(function () {{
  var m1 = mk(1), m2 = mk(2), m3 = mk(3);
  s.defer(function () {{ gcNow(); churn(); log.push('defer:' + m1.v + m1.w[1]); }});
  s.adopt(m2, function (v) {{ gcNow(); churn(); log.push('adopt:' + v.v + v.w[1] + this); }});
  s.use({{ tag: m3, [Symbol.dispose]() {{ gcNow(); churn(); log.push('use:' + this.tag.v + this.tag.w[1]); }} }});
  s.adopt(mk(6), function (v) {{ gcNow(); churn(); log.push('adopt2:' + v.v + v.w[1]); }});
  s.defer(function () {{ gcNow(); churn(); log.push('first'); }});
}})();
0;"
    );
    says_str(&mut agent, &realm, &format!("{setup}\n'' + 0"), "0");
    collect(&mut agent);
    says_str(
        &mut agent,
        &realm,
        "s.dispose(); log.join()",
        "first,adopt2:v612,use:v36,adopt:v24undefined,defer:v12",
    );
}

/// Three resources throw objects only the stack and the pending error chain reach; a fourth
/// runs last. The methods collect and allocate before they throw; the chain is read after.
#[test]
fn pending_errors_survive_collections_in_later_methods() {
    let (mut agent, realm) = world(limits());
    let setup = format!(
        "{PRELUDE}
var log = [], s = new DisposableStack(), caught, thrown = false;
(function () {{
  var e1 = {{ tag: 'e1', d: [1] }}, e2 = {{ tag: 'e2', d: [2] }}, e3 = {{ tag: 'e3', d: [3] }};
  s.defer(function () {{ gcNow(); churn(); log.push('last'); }});
  s.adopt(e3, function (e) {{ gcNow(); churn(); throw e; }});
  s.adopt(e2, function (e) {{ gcNow(); churn(); throw e; }});
  s.use({{ [Symbol.dispose]() {{ gcNow(); churn(); throw e1; }} }});
}})();
try {{ s.dispose(); }} catch (e) {{ caught = e; thrown = true; }}
churn();
[thrown, caught instanceof SuppressedError, caught.error.tag, caught.error.d[0],
 caught.suppressed instanceof SuppressedError, caught.suppressed.error.tag,
 caught.suppressed.suppressed.tag, caught.suppressed.suppressed.d[0], log.join(), s.disposed].join();"
    );
    says_str(
        &mut agent,
        &realm,
        &setup,
        "true,true,e3,3,true,e2,e1,1,last,true",
    );
}

/// A long chain: 40 `adopt` resources whose callbacks all throw (each value is an object only the
/// stack reaches); the list's room for kept values covers the errors and the chain.
#[test]
fn a_chain_of_many_throws_keeps_every_value() {
    let (mut agent, realm) = world(limits());
    let script = format!(
        "{PRELUDE}
var s = new DisposableStack(), caught;
(function () {{
  for (var i = 0; i < 40; i++) s.adopt({{ i: i }}, function (v) {{ gcNow(); throw {{ at: v.i }}; }});
}})();
try {{ s.dispose(); }} catch (e) {{ caught = e; }}
var depth = 0, seq = [], e = caught;
while (e instanceof SuppressedError) {{ seq.push(e.error.at); depth++; e = e.suppressed; }}
seq.push(e.at);
[depth, seq[0], seq[1], seq[38], seq[39], seq.length].join();"
    );
    says_str(&mut agent, &realm, &script, "39,0,1,38,39,40");
}

/// Each property of the constructor and of the prototype, against `#sec-disposablestack-objects`.
#[test]
fn the_surface_matches_the_draft() {
    checked(
        r##"
var D = DisposableStack, P = D.prototype;
eq('typeof', typeof D, 'function');
eq('length', D.length, 0);
eq('name', D.name, 'DisposableStack');
eq('length desc', desc(D, 'length'), 'false,false,true');
eq('name desc', desc(D, 'name'), 'false,false,true');
eq('[[Prototype]] of D', Object.getPrototypeOf(D) === Function.prototype, true);
eq('global desc', desc(globalThis, 'DisposableStack'), 'true,false,true');
eq('prototype desc', desc(D, 'prototype'), 'false,false,false');
eq('assign prototype', thr(function () { D.prototype = {}; }), 'TypeError');
eq('prototype kept', D.prototype === P, true);
eq('[[Prototype]] of P', Object.getPrototypeOf(P) === Object.prototype, true);
eq('keys', Reflect.ownKeys(P).map(String).join(),
   'adopt,constructor,defer,dispose,disposed,move,use,Symbol(Symbol.dispose),Symbol(Symbol.toStringTag)');
[['adopt', 2], ['defer', 1], ['dispose', 0], ['move', 0], ['use', 1]].forEach(function (e) {
  var f = P[e[0]];
  eq(e[0] + ' desc', desc(P, e[0]), 'true,false,true');
  eq(e[0] + ' length', f.length, e[1]);
  eq(e[0] + ' name', f.name, e[0]);
  eq(e[0] + ' length desc', desc(f, 'length'), 'false,false,true');
  eq(e[0] + ' name desc', desc(f, 'name'), 'false,false,true');
  eq(e[0] + ' [[Prototype]]', Object.getPrototypeOf(f) === Function.prototype, true);
  ok(e[0] + ' no prototype', !Object.prototype.hasOwnProperty.call(f, 'prototype'));
  eq(e[0] + ' not a constructor', thr(function () { new f(); }), 'TypeError');
});
var d = Object.getOwnPropertyDescriptor(P, 'disposed');
eq('disposed get', typeof d.get, 'function');
eq('disposed set', d.set, undefined);
eq('disposed enumerable', d.enumerable, false);
eq('disposed configurable', d.configurable, true);
eq('get name', d.get.name, 'get disposed');
eq('get length', d.get.length, 0);
ok('get no prototype', !Object.prototype.hasOwnProperty.call(d.get, 'prototype'));
eq('disposed assign', thr(function () { new D().disposed = true; }), 'TypeError');
eq('@@dispose is dispose', P[Symbol.dispose] === P.dispose, true);
eq('@@dispose desc', desc(P, Symbol.dispose), 'true,false,true');
eq('@@dispose name', P[Symbol.dispose].name, 'dispose');
var t = Object.getOwnPropertyDescriptor(P, Symbol.toStringTag);
eq('tag', t.value, 'DisposableStack');
eq('tag desc', desc(P, Symbol.toStringTag), 'false,false,true');
eq('toString', Object.prototype.toString.call(new D()), '[object DisposableStack]');
eq('constructor', P.constructor === D, true);
eq('constructor desc', desc(P, 'constructor'), 'true,false,true');
eq('call', thr(function () { D(); }), 'TypeError');
eq('call with a stack as this', thr(function () { D.call(new D()); }), 'TypeError');
eq('extra arguments', thr(function () { new D(1, {}, null); }), 'none');
var F = function () {};
F.prototype = null;
eq('newTarget with no prototype', Object.getPrototypeOf(Reflect.construct(D, [], F)) === P, true);
var P2 = {};
F.prototype = P2;
var r = Reflect.construct(D, [], F);
eq('newTarget prototype', Object.getPrototypeOf(r) === P2, true);
eq('newTarget instance works', Object.getOwnPropertyDescriptor(P, 'disposed').get.call(r), false);
var reads = 0;
var F2 = new Proxy(function () {}, { get: function (t, k) { if (k === 'prototype') reads++; return t[k]; } });
Reflect.construct(D, [], F2);
eq('prototype read once', reads, 1);
class S extends D {}
var x = new S();
ok('subclass', x instanceof S && x instanceof D);
eq('subclass brand', x.disposed, false);
x.defer(function () {});
var y = x.move();
eq('move prototype', Object.getPrototypeOf(y) === P, true);
eq('move not subclass', y instanceof S, false);
eq('moved from', x.disposed, true);
eq('moved to', y.disposed, false);
"##,
        60,
    );
}

/// Every method on a `this` that is no DisposableStack throws a TypeError, before any other
/// check.
#[test]
fn a_this_that_is_no_stack_throws_a_type_error() {
    checked(
        r##"
var P = DisposableStack.prototype, s = new DisposableStack();
var getter = Object.getOwnPropertyDescriptor(P, 'disposed').get;
var calls = {
  adopt: function (t) { return P.adopt.call(t, {}, function () {}); },
  defer: function (t) { return P.defer.call(t, function () {}); },
  dispose: function (t) { return P.dispose.call(t); },
  move: function (t) { return P.move.call(t); },
  use: function (t) { return P.use.call(t, null); },
  disposed: function (t) { return getter.call(t); },
  symbol: function (t) { return P[Symbol.dispose].call(t); }
};
var thises = [{}, P, new Proxy(s, {}), undefined, null, 1, 'x', true, function () {}, Object.create(s), [], Symbol.iterator];
var names = ['plain', 'prototype', 'proxy', 'undefined', 'null', 'number', 'string', 'boolean', 'function', 'inheriting', 'array', 'symbol'];
Object.keys(calls).forEach(function (m) {
  thises.forEach(function (t, i) {
    eq(m + ' on ' + names[i], thr(function () { calls[m](t); }), 'TypeError');
  });
});
eq('stack still pending', s.disposed, false);
"##,
        80,
    );
}

/// The steps of `use`, `adopt`, `defer`, `dispose`, `disposed` and `move`, each with a check that
/// tells the draft's order from another.
#[test]
fn the_methods_take_the_steps_in_the_drafts_order() {
    checked(
        r##"
var reads = 0;
var probe = { get [Symbol.dispose]() { reads++; return function () {}; } };
var gone = new DisposableStack();
gone.dispose();
eq('use on disposed', thr(function () { gone.use(probe); }), 'ReferenceError');
eq('use on disposed reads nothing', reads, 0);
eq('use(1) on disposed', thr(function () { gone.use(1); }), 'ReferenceError');
eq('adopt on disposed, not callable', thr(function () { gone.adopt({}, 1); }), 'ReferenceError');
eq('defer on disposed, not callable', thr(function () { gone.defer(1); }), 'ReferenceError');
eq('move on disposed', thr(function () { gone.move(); }), 'ReferenceError');
eq('disposed of disposed', gone.disposed, true);
eq('dispose of disposed', gone.dispose(), undefined);

var s = new DisposableStack(), trace = [];
eq('use(null)', s.use(null), null);
eq('use(undefined)', s.use(undefined), undefined);
eq('use(1)', thr(function () { s.use(1); }), 'TypeError');
eq('use("s")', thr(function () { s.use('s'); }), 'TypeError');
eq('use({})', thr(function () { s.use({}); }), 'TypeError');
eq('use(function)', thr(function () { s.use(function () {}); }), 'TypeError');
eq('method is a number', thr(function () { s.use({ [Symbol.dispose]: 1 }); }), 'TypeError');
eq('method is null', thr(function () { s.use({ [Symbol.dispose]: null }); }), 'TypeError');
eq('method is undefined', thr(function () { s.use({ [Symbol.dispose]: undefined }); }), 'TypeError');
eq('pending after refusals', s.disposed, false);

var rd = 0, o = { get [Symbol.dispose]() { rd++; return function () { trace.push('use:' + (this === o)); }; } };
eq('use returns the value', s.use(o), o);
eq('method read at use', rd, 1);
var v = { id: 'v' };
eq('adopt returns the value', s.adopt(v, function () {
  trace.push('adopt:' + (this === undefined) + ':' + arguments.length + ':' + (arguments[0] === v));
}), v);
eq('adopt not callable', thr(function () { s.adopt(v, 1); }), 'TypeError');
eq('adopt no callback', thr(function () { s.adopt(v); }), 'TypeError');
eq('defer returns undefined', s.defer(function () {
  trace.push('defer:' + (this === undefined) + ':' + arguments.length);
}), undefined);
eq('defer not callable', thr(function () { s.defer({}); }), 'TypeError');
eq('defer no argument', thr(function () { s.defer(); }), 'TypeError');
s.use(null);
eq('pending before dispose', s.disposed, false);
eq('dispose returns', s.dispose(), undefined);
eq('dispose order and this', trace.join(), 'defer:true:0,adopt:true:1:true,use:true');
eq('method read once', rd, 1);
eq('disposed after', s.disposed, true);
eq('dispose twice', s.dispose(), undefined);
eq('methods ran once', trace.length, 3);

var t2 = new DisposableStack(), seen = [];
t2.defer(function () { seen.push('A'); });
t2.defer(function () {
  seen.push('B:' + t2.disposed);
  seen.push('again:' + t2.dispose());
  seen.push(thr(function () { t2.use({ [Symbol.dispose]() {} }); }));
  seen.push(thr(function () { t2.defer(function () {}); }));
  seen.push(thr(function () { t2.adopt(1, function () {}); }));
  seen.push(thr(function () { t2.move(); }));
});
eq('dispose with reentry', t2.dispose(), undefined);
eq('reentry', seen.join(), 'B:true,again:undefined,ReferenceError,ReferenceError,ReferenceError,ReferenceError,A');

var a = new DisposableStack(), ran = [];
a.defer(function () { ran.push(1); });
a.use({ [Symbol.dispose]() { ran.push(2); } });
var b = a.move();
ok('move answers a new stack', b !== a && b instanceof DisposableStack);
eq('old stack disposed', a.disposed, true);
eq('new stack pending', b.disposed, false);
eq('move ran nothing', ran.length, 0);
eq('old dispose', a.dispose(), undefined);
eq('old dispose ran nothing', ran.length, 0);
eq('new dispose', b.dispose(), undefined);
eq('new order', ran.join(), '2,1');
b.dispose();
eq('new once', ran.length, 2);
"##,
        40,
    );
}

/// DisposeResources' errors: the later throw is `error` and the earlier is `suppressed`, every
/// method runs, a lone throw is thrown as it is, `undefined` is a value that was thrown, and the
/// stack is disposed after a `dispose()` that threw.
#[test]
fn errors_of_a_disposal_chain_as_the_draft_says() {
    checked(
        r##"
function run(fns) {
  var s = new DisposableStack(), ran = [], out = { threw: false };
  fns.forEach(function (f, i) { s.defer(function () { ran.push(i); return f(); }); });
  try { s.dispose(); } catch (e) { out.threw = true; out.value = e; }
  out.ran = ran.join(); out.stack = s;
  return out;
}
var A = { n: 'A' }, B = { n: 'B' };
var r = run([function () {}, function () { throw B; }, function () { throw A; }]);
eq('three: threw', r.threw, true);
eq('three: every method ran, last first', r.ran, '2,1,0');
ok('three: SuppressedError', r.value instanceof SuppressedError);
eq('three: error is the later throw', r.value.error, B);
eq('three: suppressed is the earlier', r.value.suppressed, A);
eq('three: no message', Object.prototype.hasOwnProperty.call(r.value, 'message'), false);
eq('three: error desc', desc(r.value, 'error'), 'true,false,true');
eq('three: suppressed desc', desc(r.value, 'suppressed'), 'true,false,true');
eq('three: disposed after throw', r.stack.disposed, true);
eq('three: dispose again', r.stack.dispose(), undefined);

r = run([function () {}, function () { throw B; }, function () {}]);
eq('one: threw', r.threw, true);
eq('one: thrown as it is', r.value, B);
eq('one: every method ran', r.ran, '2,1,0');

r = run([function () { throw undefined; }]);
eq('undefined: threw', r.threw, true);
eq('undefined: value', r.value, undefined);

r = run([function () { throw B; }, function () { throw undefined; }]);
eq('undefined first: threw', r.threw, true);
ok('undefined first: SuppressedError', r.value instanceof SuppressedError);
eq('undefined first: error', r.value.error, B);
eq('undefined first: suppressed is undefined', r.value.suppressed, undefined);
ok('undefined first: has suppressed', Object.prototype.hasOwnProperty.call(r.value, 'suppressed'));

r = run([function () { throw undefined; }, function () { throw B; }]);
ok('undefined second: SuppressedError', r.value instanceof SuppressedError);
eq('undefined second: error is undefined', r.value.error, undefined);
eq('undefined second: suppressed', r.value.suppressed, B);

r = run([function () { throw 1; }, function () { throw 2; }, function () { throw 3; }]);
eq('numbers: outer error', r.value.error, 1);
eq('numbers: inner error', r.value.suppressed.error, 2);
eq('numbers: inner suppressed', r.value.suppressed.suppressed, 3);

r = run([function () {}, function () {}]);
eq('no throw', r.threw, false);
"##,
        25,
    );
}

/// `use` hands the stack's DisposeCapability to AddDisposableResource before GetDisposeMethod
/// reads the method, and `move` gives that same record to the new stack: a getter of
/// `[Symbol.dispose]` that calls `move()` leaves the resource on the list the new stack holds
/// (`t.dispose()` runs `o` before `first`), however many times the getter moves the list on. A
/// new stack that the getter drops is kept by the old one until `use` is over.
#[test]
fn use_appends_to_the_list_it_began_with_when_a_getter_moves_the_stack() {
    let (mut agent, realm) = world(limits());
    says_str(
        &mut agent,
        &realm,
        &format!(
            "{PRELUDE}
var s = new DisposableStack(), u, ran = [];
s.defer(function () {{ ran.push('first'); }});
var o = {{ get [Symbol.dispose]() {{ u = s.move(); return function () {{ ran.push('o'); }}; }} }};
s.use(o);
eq('old stack', s.disposed, true);
eq('new stack', u.disposed, false);
u.dispose();
eq('order', ran.join(), 'o,first');

var s2 = new DisposableStack(), u2, w2, ran2 = [];
s2.defer(function () {{ ran2.push('first'); }});
s2.use({{ get [Symbol.dispose]() {{
  u2 = s2.move(); w2 = u2.move();
  return function () {{ ran2.push('o'); }};
}} }});
eq('chain: old disposed', s2.disposed && u2.disposed, true);
eq('chain: last pending', w2.disposed, false);
w2.dispose();
eq('chain: order', ran2.join(), 'o,first');

var s3 = new DisposableStack(), u3, ran3 = [];
s3.defer(function () {{ ran3.push('first'); }});
s3.use({{ get [Symbol.dispose]() {{
  u3 = s3.move(); gcNow();
  return function () {{ ran3.push('o'); }};
}} }});
gcNow();
u3.dispose();
eq('collected: order', ran3.join(), 'o,first');

var s4 = new DisposableStack(), u4, ran4 = [];
s4.defer(function () {{ ran4.push('first'); }});
eq('dropped: use ends', thr(function () {{
  s4.use({{ get [Symbol.dispose]() {{
    u4 = s4.move(); u4 = undefined; gcNow(); churn();
    return function () {{ ran4.push('o'); }};
  }} }});
}}), 'none');
gcNow();
churn();
eq('dropped: nothing ran', ran4.join(), '');
'[' + fails.join(' | ') + ']' + count;"
        ),
        "[]9",
    );
}

/// A getter of `[Symbol.dispose]` that calls `dispose()` of the same stack while `use` is
/// reading the method: the draft appends the resource to the DisposeCapability that DisposeResources
/// already ran and emptied, and nothing disposes it afterwards. The stack is disposed, a second
/// `dispose()` runs nothing, and so does the `dispose()` of the new stack of a getter that moves
/// the stack and then disposes the new one.
#[test]
fn use_with_a_getter_that_disposes_leaves_the_resource_undisposed() {
    let (mut agent, realm) = world(limits());
    says_str(
        &mut agent,
        &realm,
        &format!(
            "{PRELUDE}
var s = new DisposableStack(), ran = [];
s.defer(function () {{ ran.push('first'); }});
var o = {{ get [Symbol.dispose]() {{ s.dispose(); return function () {{ ran.push('o'); }}; }} }};
eq('use answers the value', s.use(o), o);
eq('disposed', s.disposed, true);
eq('first ran at the getter', ran.join(), 'first');
s.dispose();
eq('never disposed', ran.join(), 'first');

var t = new DisposableStack(), u, ran2 = [];
t.defer(function () {{ ran2.push('first'); }});
t.use({{ get [Symbol.dispose]() {{
  u = t.move(); u.dispose();
  return function () {{ ran2.push('o'); }};
}} }});
eq('moved then disposed', ran2.join(), 'first');
u.dispose();
t.dispose();
eq('never disposed after a move', ran2.join(), 'first');
'[' + fails.join(' | ') + ']' + count;"
        ),
        "[]6",
    );
}

/// A stack made by `move()` has the prototype of the %DisposableStack% of the realm the method
/// belongs to; a constructor called with a newTarget whose prototype is no object takes the
/// prototype of the newTarget's realm.
#[test]
fn realms_of_construct_and_move() {
    let (mut agent, realm1) = world(limits());
    let HostOutcome::Normal(realm2) = support::host::create_realm(&mut agent, None, None).unwrap()
    else {
        panic!("the second realm was not made");
    };
    let other = global(&mut agent, &realm2);
    let here = global(&mut agent, &realm1);
    agent
        .with_cx(&realm1, |cx| {
            let value = cx.get(&other).unwrap();
            let target = object(cx, &here);
            let key = PropertyKey::String(cx.new_string("other").unwrap());
            cx.set(target, key, value, true).unwrap().unwrap();
        })
        .unwrap();
    says_str(
        &mut agent,
        &realm1,
        &format!(
            "{PRELUDE}
var O = other.DisposableStack, here = DisposableStack;
ok('two realms', O !== here && O.prototype !== here.prototype);
var F = function () {{}};
F.prototype = 1;
var r = Reflect.construct(O, [], F);
eq('proto of the newTarget realm', Object.getPrototypeOf(r) === here.prototype, true);
var G = new other.Function();
G.prototype = 1;
r = Reflect.construct(here, [], G);
eq('proto of the other newTarget realm', Object.getPrototypeOf(r) === O.prototype, true);
var s = new here();
var m = O.prototype.move.call(s);
eq('move in the realm of the method', Object.getPrototypeOf(m) === O.prototype, true);
eq('moved from', s.disposed, true);
var s2 = new O();
m = here.prototype.move.call(s2);
eq('move in this realm', Object.getPrototypeOf(m) === here.prototype, true);
'[' + fails.join(' | ') + ']' + count;"
        ),
        "[]6",
    );
}

/// A loop of `use` that nothing else limits ends in the memory-budget termination with the heap
/// within its budget: the list is charged as it grows. The base is the room of a probe that ran
/// the same setup and parsed the loop (`support::host::realm_room`), which grow an arena once
/// where the realm leaves it full.
#[test]
fn a_loop_of_use_ends_in_the_memory_budget() {
    const SETUP: &str = "var o = { [Symbol.dispose]() {} }, s = new DisposableStack(), n = 0; 'x'";
    const LOOP: &str = "for (;;) { s.use(o); n++; }";
    let probe = support::host::realm_room(|agent, realm| {
        define_function(agent, realm, "gcNow", 0, gc_now, false);
        says_str(agent, realm, SETUP, "x");
        support::script::parse(agent, realm, LOOP);
    })
    .bytes;
    let (mut agent, realm) = world(Limits {
        memory_bytes: probe + FILL_ROOM,
        ..limits()
    });
    says_str(&mut agent, &realm, SETUP, "x");
    match eval(&mut agent, &realm, LOOP) {
        HostOutcome::Terminated(Termination::MemoryBudget) => {}
        other => panic!("the loop answered {other:?}"),
    }
    assert_eq!(agent.state(), AgentState::Alive);
    let held = agent.heap_bytes().unwrap();
    assert!(held <= probe + FILL_ROOM, "{held} over the budget");
    assert!(
        held > probe + FILL_ROOM / 2,
        "the list was charged: {held} after {probe}"
    );
}

/// The steps the entry `source` spent.
fn steps_of(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) -> i64 {
    match eval(agent, realm, source) {
        HostOutcome::Normal(_) => i64::try_from(agent.last_entry_steps().unwrap()).unwrap(),
        other => panic!("{source}: {other:?}"),
    }
}

/// Every call of a stack's method is charged a step beyond what a builtin call of the same shape
/// costs, and a disposal one round-step and one call-step per method beyond the call of the method
/// itself (a builtin, `Function.prototype`, that spends nothing of its own). Read from
/// `last_entry_steps()` as differences of loops of 100, never a time: `use`, `defer` and `adopt`
/// against `Array.isArray` with the same arguments, `disposed` against the getter `Map`'s `size`,
/// and a disposal of 200 methods against one of 100.
#[test]
fn calls_and_disposals_are_charged_steps() {
    let (mut agent, realm) = world(limits());
    says_str(
        &mut agent,
        &realm,
        "var fp = Function.prototype, o = { [Symbol.dispose]: fp }, m = new Map(), \
         a = new DisposableStack(), b = new DisposableStack(), s = new DisposableStack(), \
         g = new DisposableStack(); g.dispose(); 'x'",
        "x",
    );
    let loop_of = |body: &str| format!("for (var i = 0; i < {LOOP}; i++) {{ {body} }} 'x'");
    steps_of(&mut agent, &realm, &loop_of("a.defer(fp);"));
    for _ in 0..2 {
        steps_of(&mut agent, &realm, &loop_of("b.defer(fp);"));
    }
    let a = steps_of(&mut agent, &realm, "a.dispose();");
    let b = steps_of(&mut agent, &realm, "b.dispose();");
    let is_array = steps_of(&mut agent, &realm, &loop_of("Array.isArray(o);"));
    let is_array_2 = steps_of(&mut agent, &realm, &loop_of("Array.isArray(o, fp);"));
    let size = steps_of(&mut agent, &realm, &loop_of("m.size;"));
    let defer = steps_of(&mut agent, &realm, &loop_of("s.defer(fp);"));
    let used = steps_of(&mut agent, &realm, &loop_of("s.use(o);"));
    let adopt = steps_of(&mut agent, &realm, &loop_of("s.adopt(o, fp);"));
    let disposed = steps_of(&mut agent, &realm, &loop_of("s.disposed;"));
    assert_eq!(b - a, 3 * LOOP, "steps of LOOP more methods in a disposal");
    assert_eq!(defer - is_array, 2 * LOOP, "defer against a builtin call");
    assert_eq!(used - is_array, 2 * LOOP, "use against a builtin call");
    assert_eq!(adopt - is_array_2, 2 * LOOP, "adopt against a builtin call");
    assert_eq!(disposed - size, LOOP, "disposed against a builtin getter");
    let is_array_0 = steps_of(&mut agent, &realm, &loop_of("Array.isArray();"));
    let again = steps_of(&mut agent, &realm, &loop_of("g.dispose();"));
    assert_eq!(
        again - is_array_0,
        2 * LOOP,
        "dispose of a disposed stack against a builtin call"
    );
}
/// A stack object is charged for its slots: 100 stacks held by an array take more of the heap
/// than 100 plain objects held by an array, by at least 32 bytes each.
#[test]
fn a_stack_object_is_charged_for_its_slots() {
    let held = |make: &str| {
        let (mut agent, realm) = world(limits());
        says_str(
            &mut agent,
            &realm,
            &format!("var keep = []; for (var i = 0; i < 100; i++) keep.push({make}); 'x'"),
            "x",
        );
        collect(&mut agent);
        agent.heap_bytes().unwrap()
    };
    let plain = held("{}");
    let stacks = held("new DisposableStack()");
    assert!(
        stacks >= plain + 100 * 32,
        "100 stacks hold {stacks} bytes, 100 plain objects {plain}"
    );
}
