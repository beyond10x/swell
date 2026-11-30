//! More cases of `WeakRef`, the kept list and `Cx::request_collection`
//! (`story:weak-ref-and-kept-objects`). Every expected value is written from the specification
//! (`#sec-weak-ref-objects`, `#sec-addtokeptobjects`, `#sec-clear-kept-objects`,
//! `#sec-weakref-processing-model`), not from what the engine answers.
#![cfg(test)]

use crate::support;

use std::cell::Cell;

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval, eval_text};
use swell::{
    Abrupt, Agent, Completion, Cx, HostCall, Limits, Outcome as HostOutcome, Realm, Termination,
    Value,
};

/// WeakRefs made by the sweep test: 30; 8 with the feature.
const REFS: usize = if cfg!(feature = "collect-every-safe-point") {
    8
} else {
    30
};

/// Objects made to reuse the freed slots: 200; 20 with the feature.
const CHURN: usize = if cfg!(feature = "collect-every-safe-point") {
    20
} else {
    200
};

thread_local! {
    /// How many times `gcSpend` and `gcThrow` ran.
    static REQUESTS: Cell<u32> = const { Cell::new(0) };
}

fn gc_now(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

/// A host function that runs a microtask checkpoint through its `Cx`.
fn cp_now(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.perform_microtask_checkpoint()?;
    Ok(Value::Undefined)
}

/// Asks for a collection and then ends the run in `Terminated(StepBudget)`.
fn gc_spend(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    REQUESTS.with(|n| n.set(n.get() + 1));
    cx.request_collection();
    cx.charge_steps(u64::MAX)?;
    Ok(Value::Undefined)
}

/// Asks for a collection and then throws.
fn gc_throw(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    REQUESTS.with(|n| n.set(n.get() + 1));
    cx.request_collection();
    Err(Abrupt::Throw(Value::Undefined))
}

fn world(limits: Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    furnish(&mut agent, &realm);
    (agent, realm)
}

/// The host functions of [`world`].
fn furnish(agent: &mut Agent<TestHost>, realm: &Realm) {
    define_function(agent, realm, "gcNow", 0, gc_now, false);
    define_function(agent, realm, "cpNow", 0, cp_now, false);
    define_function(agent, realm, "gcSpend", 0, gc_spend, false);
    define_function(agent, realm, "gcThrow", 0, gc_throw, false);
    define_function(agent, realm, "nothing", 0, support::script::nothing, false);
}

fn says(agent: &mut Agent<TestHost>, realm: &Realm, source: &str, expected: &str) {
    assert_eq!(
        eval_text(agent, realm, source),
        Outcome::Normal(expected.to_string()),
        "{source}"
    );
}

/// The script `script`, parsed before, answers `expected`.
fn answers(agent: &mut Agent<TestHost>, realm: &Realm, script: &swell::Script, expected: &str) {
    let outcome = agent.evaluate_script(script).unwrap();
    assert_eq!(
        support::script::describe(agent, realm, outcome),
        Outcome::Normal(expected.to_string())
    );
}

fn run(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) {
    match eval(agent, realm, source) {
        HostOutcome::Normal(_) => {}
        other => panic!("{source}: {other:?}"),
    }
}

fn checkpoint(agent: &mut Agent<TestHost>) {
    match agent.perform_microtask_checkpoint().unwrap() {
        HostOutcome::Normal(_) => {}
        other => panic!("the checkpoint answered {other:?}"),
    }
}

fn collect(agent: &mut Agent<TestHost>) {
    match agent.collect().unwrap() {
        HostOutcome::Normal(_) => {}
        other => panic!("the collection answered {other:?}"),
    }
}

fn bytes(agent: &Agent<TestHost>) -> u64 {
    agent.heap_bytes().unwrap()
}

fn settle(agent: &mut Agent<TestHost>) {
    checkpoint(agent);
    collect(agent);
}

/// A target reachable only through the value of a WeakMap entry (whose key is the target, or
/// another unreachable object, or a chain of them), a target that refers to its own WeakRef, a
/// WeakRef of a WeakRef, two WeakRefs of one target: cleared; a live key keeps its value.
#[test]
fn clearing_matrix() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var wm = new WeakMap(), r = {}, lk = {}; \
         function mk(n, t) { r[n] = new WeakRef(t); } \
         (function () { var t = {}; wm.set(t, { back: t }); mk('selfkey', t); })(); \
         (function () { var k = {}, t = {}; wm.set(k, t); mk('otherkey', t); })(); \
         (function () { var k1 = {}, k2 = {}, t = {}; wm.set(k1, k2); wm.set(k2, t); mk('chain', t); })(); \
         (function () { var t = {}; wm.set(lk, t); mk('livekey', t); })(); \
         (function () { var t = {}; t.w = new WeakRef(t); r.selfref = t.w; })(); \
         (function () { var inner = new WeakRef({}); r.outer = new WeakRef(inner); })(); \
         var inner2 = new WeakRef({}); r.outer2 = new WeakRef(inner2); \
         (function () { var t = {}; r.twoA = new WeakRef(t); r.twoB = new WeakRef(t); })(); \
         0",
    );
    settle(&mut agent);
    says(
        &mut agent,
        &realm,
        "function d(n) { return r[n].deref() === undefined; } \
         [d('selfkey'), d('otherkey'), d('chain'), d('livekey'), d('selfref'), d('outer'), \
          r.outer2.deref() === inner2, inner2.deref() === undefined, d('twoA'), d('twoB')].join()",
        "\"true,true,true,false,true,true,true,true,true,true\"",
    );
}

/// Holders that keep a target: a closure, a bound function, a suspended generator, a pending
/// promise reaction, a Proxy target, a Proxy handler, a private field; Symbols held as a
/// property key, as a Map key, as the value of a live WeakMap entry; well-known Symbols; and
/// the unreachable controls, an object and Symbols, cleared. An ephemeron whose key is a Symbol
/// does not keep the key through its value.
#[test]
fn holders_and_symbols() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var r = {}, hs = [], wm = new WeakMap(), lk = {}; \
         function mk(n, t) { r[n] = new WeakRef(t); } \
         class C { #f; constructor(v) { this.#f = v; } } \
         (function () { var t = {}; mk('closure', t); hs.push(function () { return t; }); })(); \
         (function () { var t = {}; mk('bound', t); hs.push(function () {}.bind(t, 1)); t = undefined; })(); \
         (function () { var t = {}; mk('gen', t); function* g(x) { yield 1; yield x; } \
            var it = g(t); it.next(); hs.push(it); t = undefined; })(); \
         (function () { var t = {}; mk('reaction', t); var p = new Promise(function () {}); \
            p.then(function () { return t; }); hs.push(p); })(); \
         (function () { var t = {}; mk('ptarget', t); hs.push(new Proxy(t, {})); t = undefined; })(); \
         (function () { var t = {}; mk('phandler', t); hs.push(new Proxy({}, t)); t = undefined; })(); \
         (function () { var t = {}; mk('priv', t); hs.push(new C(t)); t = undefined; })(); \
         (function () { var t = {}; mk('ctl', t); })(); \
         (function () { var s = Symbol('k'); mk('symkey', s); var o = {}; o[s] = 1; hs.push(o); s = undefined; })(); \
         (function () { var s = Symbol('m'); mk('symmap', s); hs.push(new Map([[s, 1]])); s = undefined; })(); \
         (function () { var s = Symbol('e'); wm.set(s, { s: s }); mk('symeph', s); })(); \
         (function () { var s = Symbol('v'); wm.set(lk, s); mk('symvalue', s); })(); \
         (function () { var s = Symbol('w'); wm.set(s, 1); hs.push(s); mk('symlive', s); })(); \
         mk('symctl', Symbol('c')); mk('wk', Symbol.iterator); mk('wk2', Symbol.asyncIterator); \
         0",
    );
    settle(&mut agent);
    says(
        &mut agent,
        &realm,
        "function d(n) { return r[n].deref() === undefined; } \
         ['closure', 'bound', 'gen', 'reaction', 'ptarget', 'phandler', 'priv', 'ctl', 'symkey', \
          'symmap', 'symeph', 'symvalue', 'symlive', 'symctl'].map(function (n) { return n + ':' + d(n); }).join() \
         + ';' + (r.wk.deref() === Symbol.iterator) + ',' + (r.wk2.deref() === Symbol.asyncIterator)",
        "\"closure:false,bound:false,gen:false,reaction:false,ptarget:false,phandler:false,priv:false,\
ctl:true,symkey:false,symmap:false,symeph:true,symvalue:false,symlive:false,symctl:true;true,true\"",
    );
    says(
        &mut agent,
        &realm,
        "var a = 0, b = 0; try { new WeakRef(Symbol.for('x')); } catch (e) { a = e.constructor === TypeError; } \
         try { WeakRef(Symbol.iterator); } catch (e) { b = e.constructor === TypeError; } [a, b].join()",
        "\"true,true\"",
    );
}

/// The arguments object of a live frame keeps its target when a collection runs in the frame.
#[test]
fn arguments_object_keeps_its_target() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var tt = {}, wa = new WeakRef(tt); \
         function takeT() { var q = tt; tt = undefined; return q; } \
         function f(a) { 'use strict'; var z = arguments; a = undefined; gcNow(); return wa.deref() !== undefined; } 0",
    );
    checkpoint(&mut agent);
    says(&mut agent, &realm, "f(takeT())", "true");
}

/// A target made during the construction itself survives a collection that the read of the new
/// target's `prototype` runs (a Proxy trap asks for it), for an object and for a Symbol target.
#[test]
fn a_collection_inside_the_construction_keeps_the_target() {
    let (mut agent, realm) = world(limits());
    says(
        &mut agent,
        &realm,
        "var nt = new Proxy(function () {}, { get: function (t, k) { gcNow(); nothing(); nothing(); return t[k]; } }); \
         var a = Reflect.construct(WeakRef, [{}], nt), b = Reflect.construct(WeakRef, [Symbol('q')], nt); \
         var dr = WeakRef.prototype.deref; \
         [dr.call(a) !== undefined, typeof dr.call(b)].join()",
        "\"true,symbol\"",
    );
    checkpoint(&mut agent);
    collect(&mut agent);
    says(
        &mut agent,
        &realm,
        "[dr.call(a) === undefined, dr.call(b) === undefined].join()",
        "\"true,true\"",
    );
}

/// ClearKeptObjects does not run at a checkpoint a host function makes inside a running script:
/// the target `deref()` returned stays until the script's own synchronous run ends.
#[test]
fn a_checkpoint_inside_a_running_script_does_not_clear_the_kept_list() {
    let (mut agent, realm) = world(limits());
    run(&mut agent, &realm, "var t = {}, wr = new WeakRef(t); 0");
    checkpoint(&mut agent);
    says(
        &mut agent,
        &realm,
        "wr.deref(); t = undefined; cpNow(); gcNow(); wr.deref() !== undefined",
        "true",
    );
}

/// The same inside a job: the checkpoint the host function asks for returns at once.
#[test]
fn a_checkpoint_inside_a_job_does_not_clear_the_kept_list() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var t = {}, wr = new WeakRef(t), res = null; 0",
    );
    checkpoint(&mut agent);
    run(
        &mut agent,
        &realm,
        "Promise.resolve().then(function () { wr.deref(); t = undefined; cpNow(); gcNow(); \
         res = wr.deref() !== undefined; }); 0",
    );
    checkpoint(&mut agent);
    says(&mut agent, &realm, "res", "true");
}

/// The outermost checkpoint empties the list: after the script that dereferenced has ended, a
/// checkpoint the host makes from `with_cx` (no host function running) clears it, and the next
/// collection clears the target. A checkpoint made by a host function inside a running script
/// first leaves the list, as the case above says.
#[test]
fn a_checkpoint_from_with_cx_after_the_script_clears_the_kept_list() {
    let (mut agent, realm) = world(limits());
    run(&mut agent, &realm, "var t = {}, wr = new WeakRef(t); 0");
    checkpoint(&mut agent);
    run(&mut agent, &realm, "wr.deref(); t = undefined; 0");
    collect(&mut agent);
    says(&mut agent, &realm, "wr.deref() !== undefined", "true");
    let report = agent
        .with_cx(&realm, |cx| cx.perform_microtask_checkpoint())
        .unwrap();
    assert!(
        report.is_ok(),
        "the checkpoint from with_cx returned normally"
    );
    collect(&mut agent);
    says(&mut agent, &realm, "wr.deref() === undefined", "true");
}

/// A checkpoint whose job ends in `Terminated(MemoryBudget)` leaves the kept list; the agent is
/// alive, the next entry runs after the collection, and the next checkpoint that returns clears.
/// The budget is the room of a probe that ran the two scripts before the checkpoint and parsed
/// the two read after it (they grow an arena once where the realm leaves one full) plus 64 KiB,
/// 24 KiB with the feature. The agent parses the two reads at the same point, before the budget
/// matters.
#[test]
fn a_memory_budget_termination_leaves_the_kept_list() {
    const SETUP: &str = "var t = {}, wr = new WeakRef(t); 0";
    const JOB: &str = "Promise.resolve().then(function () { wr.deref(); t = undefined; \
                       var keep = []; for (;;) keep.push({}); }); 0";
    const READS: [&str; 2] = ["wr.deref() !== undefined", "wr.deref() === undefined"];
    let probe = support::host::realm_room(|agent, realm| {
        furnish(agent, realm);
        run(agent, realm, SETUP);
        for source in READS {
            support::script::parse(agent, realm, source);
        }
        checkpoint(agent);
        run(agent, realm, JOB);
    })
    .bytes;
    let room = if cfg!(feature = "collect-every-safe-point") {
        24 * 1024
    } else {
        64 * 1024
    };
    let (mut agent, realm) = world(Limits {
        memory_bytes: probe + room,
        ..limits()
    });
    run(&mut agent, &realm, SETUP);
    let [kept, cleared] = READS.map(|source| support::script::parse(&mut agent, &realm, source));
    checkpoint(&mut agent);
    run(&mut agent, &realm, JOB);
    match agent.perform_microtask_checkpoint().unwrap() {
        HostOutcome::Terminated(Termination::MemoryBudget) => {}
        other => panic!("the checkpoint answered {other:?}"),
    }
    assert_eq!(agent.state(), swell::AgentState::Alive);
    collect(&mut agent);
    answers(&mut agent, &realm, &kept, "true");
    checkpoint(&mut agent);
    collect(&mut agent);
    answers(&mut agent, &realm, &cleared, "true");
}

/// A sweep of the memory budget over a loop of `new WeakRef({})` and `deref()`: every budget
/// ends in a termination with the agent alive, and after a checkpoint and a collection the
/// counter is where it started. The agent parses its three scripts (the loop, the statement each
/// cycle ends with and the final check) before the budget matters and runs the check once
/// before the loop: the loop takes the room of the budget with the arena of objects, so a first
/// run of the check after it needed a growth of an arena the room no longer held (at 1 and at 512
/// host functions of `task test-realm-sizes`); after the loop the check takes the slots its
/// first run freed. `live_bytes()` after that first run, its checkpoint and a collection is the
/// reading before it: a charge the first WeakRef of the agent keeps shows there. The rooms are
/// over the room of a probe that did the same up to the loop (`support::host::realm_room`): a
/// parse may take the last free slot of an arena the realm leaves full and grow it (by 114,688
/// bytes at 64 host functions of `task test-realm-sizes`, more than the least room).
#[test]
fn memory_budget_sweep_returns_the_counter() {
    const SETUP: &str = "var w = 0, n = 0; 0";
    const SCRIPTS: [&str; 3] = [
        "for (;;) new WeakRef({}).deref();",
        "w = 0; 0",
        "typeof new WeakRef({}).deref()",
    ];
    let probe = support::host::realm_room(|agent, realm| {
        furnish(agent, realm);
        run(agent, realm, SETUP);
        let [_, reset, check] = SCRIPTS.map(|source| support::script::parse(agent, realm, source));
        checkpoint(agent);
        answers(agent, realm, &check, "\"object\"");
        answers(agent, realm, &reset, "0");
        checkpoint(agent);
    })
    .bytes;
    let rooms: &[u64] = if cfg!(feature = "collect-every-safe-point") {
        &[9]
    } else {
        &[24, 59, 161]
    };
    for &kib in rooms {
        let (mut agent, realm) = world(Limits {
            memory_bytes: probe + kib * 1024,
            ..limits()
        });
        run(&mut agent, &realm, SETUP);
        let [endless, reset, check] =
            SCRIPTS.map(|source| support::script::parse(&mut agent, &realm, source));
        checkpoint(&mut agent);
        collect(&mut agent);
        let base_live = agent.live_bytes().unwrap();
        answers(&mut agent, &realm, &check, "\"object\"");
        answers(&mut agent, &realm, &reset, "0");
        checkpoint(&mut agent);
        collect(&mut agent);
        assert_eq!(
            agent.live_bytes().unwrap(),
            base_live,
            "{kib} KiB: the first WeakRef left bytes"
        );
        let mut after = Vec::new();
        for cycle in 0..3 {
            match agent.evaluate_script(&endless).unwrap() {
                HostOutcome::Terminated(Termination::MemoryBudget) => {}
                other => panic!("{kib} KiB: the loop answered {other:?}"),
            }
            assert_eq!(agent.state(), swell::AgentState::Alive, "{kib} KiB");
            match agent.evaluate_script(&reset).unwrap() {
                HostOutcome::Normal(_) => {}
                other => panic!("{kib} KiB: the reset answered {other:?}"),
            }
            checkpoint(&mut agent);
            collect(&mut agent);
            assert_eq!(
                agent.live_bytes().unwrap(),
                base_live,
                "{kib} KiB, cycle {cycle}: the live bytes return"
            );
            after.push(bytes(&agent));
        }
        // The arenas keep their room, so `heap_bytes()` does not fall back; but a charge left
        // behind by a cycle would show as a rise between two cycles of the same loop.
        assert_eq!(after[1], after[2], "{kib} KiB: no charge is left per cycle");
        answers(&mut agent, &realm, &check, "\"object\"");
    }
}

/// The same sweep over the step budget, at 8 counts: the loop ends in `Terminated(StepBudget)` at
/// every count, the agent is alive, and the counter returns after the checkpoint and a
/// collection. The base is read after a first run of the same loop, its checkpoint and its
/// collection: the WeakRefs and targets of that run grow the arena of objects once where the
/// realm leaves it full (a doubling of 114,688 bytes at 428 places, at 161 steps), the arena keeps
/// that capacity, and the second run takes the slots the first freed. A charge a run leaves (the
/// kept list's table, a WeakRef's record) is in the base once and rises the counter again. The
/// first run cannot show a charge kept only at the first WeakRef of an agent, which lands in the
/// base; `memory_budget_sweep_returns_the_counter` reads `live_bytes()` before and after the
/// first WeakRef of its agent and sees a charge kept at every WeakRef from one cycle to the next.
#[test]
fn step_budget_sweep_returns_the_counter() {
    let counts: &[u64] = &[24, 31, 43, 59, 83, 117, 161, 223];
    let source = "for (;;) { w = new WeakRef({}); w.deref(); }";
    for &steps in counts {
        let (mut agent, realm) = world(Limits {
            steps_per_entry: steps,
            ..limits()
        });
        run(&mut agent, &realm, "var w = 0; 0");
        let mut readings = Vec::new();
        for _ in 0..2 {
            checkpoint(&mut agent);
            collect(&mut agent);
            readings.push(bytes(&agent));
            match eval(&mut agent, &realm, source) {
                HostOutcome::Terminated(Termination::StepBudget) => {}
                other => panic!("{steps} steps: the loop answered {other:?}"),
            }
            assert_eq!(agent.state(), swell::AgentState::Alive, "{steps} steps");
            run(&mut agent, &realm, "w = 0; 0");
        }
        checkpoint(&mut agent);
        collect(&mut agent);
        assert_eq!(
            bytes(&agent),
            readings[1],
            "{steps} steps: the counter returns ({readings:?})"
        );
    }
}

/// A WeakRef nothing reaches is swept in the collection that would clear it; the slot it
/// leaves is reused by new objects and a live WeakRef whose target was freed is never answered
/// another object; the counter returns.
#[test]
fn an_unreachable_weak_ref_is_swept_and_its_slots_are_reused() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var keep = [], churn = [], i = 0, t = 0, j = 0, k = 0, bad = 0; 0",
    );
    settle(&mut agent);
    let base = agent.live_bytes().unwrap();
    run(
        &mut agent,
        &realm,
        &format!(
            "for (i = 0; i < {REFS}; i++) {{ t = {{}}; new WeakRef(t); keep.push(new WeakRef({{ i: i }})); }} t = 0; i = 0; 0"
        ),
    );
    checkpoint(&mut agent);
    collect(&mut agent);
    run(
        &mut agent,
        &realm,
        &format!("for (j = 0; j < {CHURN}; j++) churn.push({{ j: j }}); 0"),
    );
    says(
        &mut agent,
        &realm,
        "bad = 0; for (k = 0; k < keep.length; k++) if (keep[k].deref() !== undefined) bad++; bad",
        "0",
    );
    run(
        &mut agent,
        &realm,
        "keep = []; churn = []; j = 0; k = 0; bad = 0; 0",
    );
    settle(&mut agent);
    assert_eq!(agent.live_bytes().unwrap(), base);
}

/// `request_collection` twice makes one collection and leaves no flag behind: a later
/// `with_cx` call whose closure makes garbage keeps it; a request made by a host function that
/// then ends the run in a termination, or throws, is served by the end of the entry. It reads
/// `live_bytes()`: its claim is the collection served, not the reuse of slots, which the tests
/// that run inside `support::host::assert_the_runs_reuse_their_slots` hold.
#[test]
fn a_request_is_served_once_and_not_lost() {
    let (mut agent, realm) = world(Limits {
        steps_per_entry: 1_000_000,
        ..limits()
    });
    run(&mut agent, &realm, "gcNow(); gcNow(); 0");
    let garbage = |cx: &mut Cx<'_, TestHost>| {
        cx.new_string("a String made inside the call and dropped")
            .unwrap();
    };
    // The readings are `live_bytes()`: garbage not yet collected is in it, and a collection
    // takes it out, while a script's records may take the last free slot of an arena the realm
    // leaves full and grow it (by 57,344 bytes at 4 host functions of `task test-realm-sizes`),
    // which `heap_bytes()` keeps.
    let live = |agent: &Agent<TestHost>| agent.live_bytes().unwrap();
    collect(&mut agent);
    let base = live(&agent);
    agent.with_cx(&realm, garbage).unwrap();
    assert!(live(&agent) > base, "the flag did not linger");
    collect(&mut agent);

    let before = live(&agent);
    let big = "var s = 'x'.repeat(20000); s = undefined; ";
    for host in ["gcSpend", "gcThrow"] {
        let outcome = eval(&mut agent, &realm, &format!("{big}{host}(); 0"));
        match (host, outcome) {
            ("gcSpend", HostOutcome::Terminated(Termination::StepBudget)) => {}
            ("gcThrow", HostOutcome::Throw(_)) => {}
            (host, other) => panic!("{host} answered {other:?}"),
        }
        let after = live(&agent);
        assert!(
            after < before + 10_000,
            "{host}: the request was lost: {after} after {before}"
        );
        collect(&mut agent);
    }
    // The control: the same garbage with no request stays until a collection.
    let outcome = eval(&mut agent, &realm, &format!("{big}nothing(); 0"));
    assert!(matches!(outcome, HostOutcome::Normal(_)));
    if !cfg!(feature = "collect-every-safe-point") {
        assert!(
            live(&agent) >= before + 20_000,
            "the control keeps its garbage"
        );
    }
    assert_eq!(REQUESTS.with(Cell::get), 2);
}

/// A served request spends no step, and neither does the clearing at a checkpoint add one: the
/// same script with `gcNow()` and with `nothing()` spends the same steps.
#[test]
fn a_request_costs_no_step() {
    let (mut agent, realm) = world(limits());
    let steps = |agent: &mut Agent<TestHost>, f: &str| {
        run(
            agent,
            &realm,
            &format!("var o = new WeakRef({{}}); o.deref(); {f}(); o.deref(); 0"),
        );
        agent.last_entry_steps().unwrap()
    };
    let with = steps(&mut agent, "gcNow");
    let without = steps(&mut agent, "nothing");
    assert_eq!(with, without);
}

fn constructor_and_prototype_probe() -> &'static str {
    "var out = [], d = function (o, k) { var p = Object.getOwnPropertyDescriptor(o, k); \
       return p.writable + '/' + p.enumerable + '/' + p.configurable; }; \
     try { WeakRef({}); out.push('call:no'); } catch (e) { out.push('call:' + (e.constructor === TypeError)); } \
     out.push(WeakRef.length, WeakRef.name, d(WeakRef, 'prototype'), d(WeakRef.prototype, 'constructor'), \
       d(WeakRef.prototype, 'deref'), WeakRef.prototype.deref.length, WeakRef.prototype.deref.name, \
       d(WeakRef.prototype, Symbol.toStringTag), WeakRef.prototype[Symbol.toStringTag], \
       Reflect.ownKeys(WeakRef.prototype).map(String).join('|'), \
       Object.prototype.toString.call(new WeakRef({})), Object.getPrototypeOf(WeakRef) === Function.prototype, \
       Object.getPrototypeOf(WeakRef.prototype) === Object.prototype); \
     var bad = new Proxy(function () {}, { get: function (t, k) { if (k === 'prototype') throw new RangeError('read'); return t[k]; } }); \
     try { Reflect.construct(WeakRef, [1], bad); out.push('prim:no'); } catch (e) { out.push('prim:' + e.constructor.name); } \
     try { Reflect.construct(WeakRef, [{}], bad); out.push('obj:no'); } catch (e) { out.push('obj:' + e.constructor.name); } \
     class Sub extends WeakRef { constructor(t) { super(t); this.extra = 1; } } \
     var s = new Sub({}); out.push(s instanceof Sub, s instanceof WeakRef, typeof s.deref(), s.extra); \
     ['deref'].forEach(function (m) { [undefined, null, 1, 'x', {}, [], new WeakMap(), Symbol.iterator].forEach(function (v) { \
       try { WeakRef.prototype.deref.call(v); out.push('thisok'); } catch (e) { out.push(e.constructor === TypeError); } }); }); \
     out.join()"
}

#[test]
fn constructor_and_prototype() {
    let (mut agent, realm) = world(limits());
    says(
        &mut agent,
        &realm,
        constructor_and_prototype_probe(),
        "\"call:true,1,WeakRef,false/false/false,true/false/true,true/false/true,0,deref,\
false/false/true,WeakRef,constructor|deref|Symbol(Symbol.toStringTag),[object WeakRef],true,true,\
prim:TypeError,obj:RangeError,true,true,object,1,true,true,true,true,true,true,true,true\"",
    );
}

/// The constructor of another realm with a new target of the first realm whose `prototype` is
/// not an object takes the prototype of the realm of the new target (GetFunctionRealm), and
/// `deref` of one realm works on a WeakRef of the other.
#[test]
fn another_realm() {
    let mut agent = agent_with(limits()).unwrap();
    let a = realm(&mut agent);
    let b = realm(&mut agent);
    let wr_b = match eval(&mut agent, &b, "new WeakRef(({ k: 7 }));") {
        HostOutcome::Normal(root) => root,
        other => panic!("{other:?}"),
    };
    let f_b = match eval(
        &mut agent,
        &b,
        "(function () { var F = function () {}; F.prototype = null; return F; })();",
    ) {
        HostOutcome::Normal(root) => root,
        other => panic!("{other:?}"),
    };
    let probe = match eval(
        &mut agent,
        &a,
        "(function (w, F) { \
           var made = Reflect.construct(WeakRef, [{}], F); \
           return [WeakRef.prototype.deref.call(w).k, Object.getPrototypeOf(made) === Object.getPrototypeOf(w), \
             Object.getPrototypeOf(made) === WeakRef.prototype, w instanceof WeakRef, \
             Object.prototype.toString.call(w)].join(); });",
    ) {
        HostOutcome::Normal(root) => root,
        other => panic!("{other:?}"),
    };
    let undefined = agent
        .with_cx(&a, |cx| cx.root(Value::Undefined).unwrap())
        .unwrap();
    let outcome = agent.call(&a, &probe, &undefined, &[&wr_b, &f_b]).unwrap();
    assert_eq!(
        support::script::describe(&mut agent, &a, outcome),
        Outcome::Normal("\"7,true,false,false,[object WeakRef]\"".to_string())
    );
}

/// The same scenarios in two agents with the same seeds give the same text, steps and bytes:
/// a collection asked for inside a job, one asked for after the target was released, and one
/// asked for with the target still held.
#[test]
fn determinism_with_requests() {
    let scenario = || {
        let (mut agent, realm) = world(limits());
        let mut trail = Vec::new();
        let mut step = |agent: &mut Agent<TestHost>, source: &str| {
            let text = eval_text(agent, &realm, source);
            trail.push(format!(
                "{text:?} steps={} bytes={}",
                agent.last_entry_steps().unwrap(),
                bytes(agent)
            ));
        };
        step(
            &mut agent,
            "var t = {}, u = {}, s = Symbol('s'), wt = new WeakRef(t), wu = new WeakRef(u), ws = new WeakRef(s), log = []; 0",
        );
        checkpoint(&mut agent);
        step(
            &mut agent,
            "gcNow(); [wt.deref() === t, wu.deref() === u, ws.deref() === s].join()",
        );
        step(
            &mut agent,
            "u = undefined; gcNow(); wu.deref() === undefined",
        );
        checkpoint(&mut agent);
        step(
            &mut agent,
            "Promise.resolve().then(function () { log.push(wt.deref() === t); t = undefined; s = undefined; gcNow(); \
             log.push(wt.deref() === undefined, ws.deref() === undefined); }); 0",
        );
        checkpoint(&mut agent);
        step(&mut agent, "log.join()");
        collect(&mut agent);
        step(&mut agent, "[wt.deref(), ws.deref()].join()");
        trail.push(format!("after {}", bytes(&agent)));
        trail
    };
    assert_eq!(scenario(), scenario());
}
