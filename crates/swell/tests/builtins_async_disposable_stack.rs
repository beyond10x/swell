//! `AsyncDisposableStack.prototype.disposeAsync` (`#sec-asyncdisposablestack.prototype.disposeasync`,
//! `story:async-disposable-stack`): a built-in async function (`docs/design/engine.md`, "A
//! built-in async function") that drives the resumable async DisposeResources
//! (`#sec-disposeresources`) of the disposal core, awaiting the result of each dispose method in
//! turn. The behaviour of the clauses is held by the test262 part run of the story; these tests
//! hold what only a host can see: the order and the jobs of the awaits, the chain of errors, a
//! collection while the disposal waits, and HOST-282 (`docs/design/host-interface.md`). Run also
//! with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::cell::RefCell;

use support::host::{TestHost, agent_with, limits, realm, stack_with_room};
use support::script::{Outcome, define_function, eval, eval_text};
use support::stack::{BUILTINS_REENTRY, on_bounded_stack, stack_agent, stack_limits, test_path};
use swell::{
    Agent, AgentState, CheckpointReport, Completion, Cx, HostCall, InterruptHandle,
    Outcome as HostOutcome, PromiseState, Realm, Root, Termination, Value,
};

/// The step budget of the termination test: room for its setup script, and few enough steps that
/// the loop which spends it stays cheap with a collection at every safe point.
const STEP_BUDGET: u64 = if cfg!(feature = "collect-every-safe-point") {
    400
} else {
    1_000
};

/// The host function `gcNow`: it asks for a collection at the next safe point.
fn gc_now(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

/// An agent of the test host whose entries have `steps` steps, and a realm whose global `gcNow`
/// is the host function of this file.
fn world_steps(steps: u64) -> (Agent<TestHost>, Realm) {
    let mut limits = limits();
    limits.steps_per_entry = steps;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "gcNow", 0, gc_now, false);
    (agent, realm)
}

/// The script `source`, which must complete normally: its completion value.
fn run(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) -> Root {
    match eval(agent, realm, source) {
        HostOutcome::Normal(value) => value,
        other => panic!("{source:?} answered {other:?}"),
    }
}

/// The text of `String(expression)`.
fn text(agent: &mut Agent<TestHost>, realm: &Realm, expression: &str) -> String {
    match eval_text(agent, realm, &format!("String({expression})")) {
        Outcome::Normal(shown) => shown
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .unwrap_or(&shown)
            .to_string(),
        other => panic!("{expression:?} answered {other:?}"),
    }
}

/// A checkpoint that must answer `Normal`: its report.
fn normal(agent: &mut Agent<TestHost>) -> CheckpointReport {
    match agent.perform_microtask_checkpoint().unwrap() {
        HostOutcome::Normal(report) => report,
        other => panic!("the checkpoint answered {other:?}"),
    }
}

/// A checkpoint that must answer `Terminated`: its reason.
fn terminated(agent: &mut Agent<TestHost>) -> Termination {
    match agent.perform_microtask_checkpoint().unwrap() {
        HostOutcome::Terminated(termination) => termination,
        other => panic!("the checkpoint answered {other:?}"),
    }
}

/// A checkpoint report.
fn report(promise_jobs: u64, host_microtasks: u64) -> CheckpointReport {
    CheckpointReport {
        promise_jobs,
        host_microtasks,
    }
}

/// HOST-282 (`docs/design/host-interface.md`): a termination while `disposeAsync` runs, in a
/// dispose method it called, ends the run with that termination, runs no further dispose
/// method and no other script, and leaves the promise the call returned pending. A stack of three
/// `defer`red functions is disposed: the one added last is called by the call itself and logs;
/// the second awaited method, called by the job after that await, loops until the step budget
/// ends the checkpoint in `Terminated(StepBudget)`; the third, which would bump a global, is
/// never called: a second entry reads the global 0. The promise recorded in a global is still
/// pending after that entry and after a later checkpoint, which answers `Normal` with both counts
/// 0, and the agent is `Alive`.
#[test]
fn host_282_a_termination_in_dispose_async_leaves_its_promise_pending() {
    let (mut agent, realm) = world_steps(STEP_BUDGET);
    let promise = run(
        &mut agent,
        &realm,
        "var log = [], bumped = 0;\n\
         var stack = new AsyncDisposableStack();\n\
         stack.defer(function () { bumped++; });\n\
         stack.defer(function () { log.push('second'); for (;;) {} });\n\
         stack.defer(function () { log.push('first'); });\n\
         var p = stack.disposeAsync();\n\
         p;",
    );
    assert_eq!(text(&mut agent, &realm, "log.join()"), "first");
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Pending)
    ));
    assert_eq!(terminated(&mut agent), Termination::StepBudget);
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "log.join() + ' ' + bumped + ' ' + stack.disposed"
        ),
        "first,second 0 true"
    );
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Pending)
    ));
    assert_eq!(normal(&mut agent), report(0, 0));
    assert_eq!(text(&mut agent, &realm, "bumped"), "0");
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Pending)
    ));
}

/// The methods of [`dispose_async_awaits_each_method_in_turn_and_chains_rejections`]:
/// `method(name, failure)` logs its name when called and answers a promise that a later job
/// settles, logging `<name> settles` first, with a rejection with `failure` unless that is
/// undefined; `thrower(name, failure)` logs and throws `failure` at once.
const METHODS: &str = "var log = [], settled;\n\
     function method(name, failure) {\n\
       return function () {\n\
         log.push(name);\n\
         return new Promise(function (resolve, reject) {\n\
           Promise.resolve().then(function () {\n\
             log.push(name + ' settles');\n\
             if (failure === undefined) resolve(); else reject(failure);\n\
           });\n\
         });\n\
       };\n\
     }\n\
     function thrower(name, failure) {\n\
       return function () { log.push(name); throw failure; };\n\
     }\n";

/// `#sec-disposeresources` for an async scope, through `disposeAsync`: three methods are called
/// in the reverse order of their addition, the result of each awaited before the next is called;
/// the one added last answers a promise that a later job rejects with `e3`, the second throws
/// `e2` at once (no await for a throw), the one added first answers a promise that a later job
/// rejects with `e1`. The call returns after calling the first method; the next is called by the
/// job that continues the await, so the log reads each name in turn with the settling jobs
/// between; five jobs run (the two settling ones, the two continuations and the reaction that
/// records the rejection). The rejection is `SuppressedError(e1, SuppressedError(e2, e3))`, each
/// with its own properties `error` and `suppressed` and no `message`, and the stack is disposed.
#[test]
fn dispose_async_awaits_each_method_in_turn_and_chains_rejections() {
    let (mut agent, realm) = world_steps(limits().steps_per_entry);
    run(&mut agent, &realm, METHODS);
    let promise = run(
        &mut agent,
        &realm,
        "var stack = new AsyncDisposableStack();\n\
         stack.defer(method('first added', 'e1'));\n\
         stack.defer(thrower('second added', 'e2'));\n\
         stack.defer(method('last added', 'e3'));\n\
         var p = stack.disposeAsync();\n\
         log.push('after the call');\n\
         p.then(null, function (reason) { settled = reason; });\n\
         p;",
    );
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "last added,after the call"
    );
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Pending)
    ));
    assert_eq!(normal(&mut agent), report(5, 0));
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "last added,after the call,last added settles,second added,first added,\
         first added settles"
    );
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Rejected(_))
    ));
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "[settled instanceof SuppressedError, settled.error,\n\
              settled.suppressed instanceof SuppressedError, settled.suppressed.error,\n\
              settled.suppressed.suppressed, Object.getOwnPropertyNames(settled).join('+'),\n\
              Object.getOwnPropertyNames(settled.suppressed).join('+'), stack.disposed].join('|')"
        ),
        "true|e1|true|e2|e3|error+suppressed|error+suppressed|true"
    );
}

/// A disposal that waits on a promise holds what it has not disposed yet: a stack with three
/// resources, the first to be disposed an object whose `[Symbol.asyncDispose]` answers a promise
/// that stays pending, is disposed by a call; the stack, the objects and the functions are
/// referenced from nowhere but the list the activation holds, and `collect()` runs while the
/// first method's promise is pending. The script then settles that promise and a checkpoint runs
/// the other two methods; the second, which asks for a collection at the next safe point while
/// the third waits only in the list the core keeps for the round, so it too is called: the log
/// reads `use`, `adopt resource`, `last`, and the promise of the call is fulfilled.
#[test]
fn a_suspended_dispose_async_survives_collect() {
    let (mut agent, realm) = world_steps(limits().steps_per_entry);
    let promise = run(
        &mut agent,
        &realm,
        "var log = [], release;\n\
         var p = (function () {\n\
           var stack = new AsyncDisposableStack();\n\
           stack.defer(function () { log.push('last'); });\n\
           stack.adopt({ tag: 'resource' }, function (value) {\n\
             gcNow();\n\
             log.push('adopt ' + value.tag);\n\
           });\n\
           var resource = {};\n\
           resource[Symbol.asyncDispose] = function () {\n\
             log.push('use');\n\
             return new Promise(function (resolve) { release = resolve; });\n\
           };\n\
           stack.use(resource);\n\
           return stack.disposeAsync();\n\
         })();\n\
         p;",
    );
    assert_eq!(text(&mut agent, &realm, "log.join()"), "use");
    assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Pending)
    ));
    assert_eq!(normal(&mut agent), report(0, 0));
    run(&mut agent, &realm, "release();");
    assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
    normal(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "use,adopt resource,last"
    );
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Fulfilled(_))
    ));
}

thread_local! {
    static INTERRUPT: RefCell<Option<InterruptHandle>> = const { RefCell::new(None) };
}

fn interrupt_now(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    INTERRUPT.with(|cell| {
        if let Some(handle) = cell.borrow().as_ref() {
            handle.interrupt();
        }
    });
    Ok(Value::Undefined)
}

fn world_with(limits: swell::Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    INTERRUPT.with(|cell| *cell.borrow_mut() = Some(agent.interrupt_handle()));
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "gcNow", 0, gc_now, false);
    define_function(&mut agent, &realm, "interruptNow", 0, interrupt_now, false);
    (agent, realm)
}

fn world() -> (Agent<TestHost>, Realm) {
    world_with(limits())
}

fn drain(agent: &mut Agent<TestHost>) {
    match agent.perform_microtask_checkpoint().unwrap() {
        HostOutcome::Normal(_) => {}
        other => panic!("the checkpoint answered {other:?}"),
    }
}

/// `flat` lists the tags and the `ran` marks of the captured objects along it.
const HELPERS: &str = "var log = [], settled, p;\n\
    function junk() { var a = []; for (var i = 0; i < JUNK; i++) a.push({ i: i, s: 'x' + i }); return a; }\n\
    function flat(err) {\n\
      var out = [];\n\
      while (err instanceof SuppressedError) {\n\
        out.push(err.error.tag + ':' + err.error.from.ran);\n\
        err = err.suppressed;\n\
      }\n\
      out.push(err.tag + ':' + err.from.ran);\n\
      return out.join();\n\
    }\n";

/// The helpers with the number of objects `junk` allocates: few when every safe point collects.
fn helpers() -> String {
    let junk = if cfg!(feature = "collect-every-safe-point") {
        4
    } else {
        30
    };
    HELPERS.replace("JUNK", &junk.to_string())
}

/// The step budget of the termination cases.
const LOOP_BUDGET: u64 = if cfg!(feature = "collect-every-safe-point") {
    700
} else {
    3_000
};

/// Item 1: five resources whose values and methods only the list holds, every method forcing a
/// collection and allocating, mixed in kind (a sync throw, a late rejection, adopt with an
/// argument that only the list holds, the sync fallback, `use` of an inline object); the chain
/// holds the captured objects.
const FIVE: &str = "function fill(s) {\n\
      (function () {\n\
        var o1 = { ran: 0 };\n\
        s.use({ [Symbol.asyncDispose]: function () { gcNow(); junk(); o1.ran = 1; log.push(1); junk(); throw { tag: 'e1', from: o1 }; } });\n\
        var o2 = { ran: 0 };\n\
        s.defer(function () { gcNow(); junk(); o2.ran = 2; log.push(2); return Promise.reject({ tag: 'e2', from: o2 }); });\n\
        var o3 = { ran: 0 };\n\
        s.adopt({ o: o3 }, function (v) { gcNow(); junk(); v.o.ran = 3; log.push(3); junk(); throw { tag: 'e3', from: v.o }; });\n\
        var o4 = { ran: 0 };\n\
        s.use({ [Symbol.dispose]: function () { gcNow(); junk(); o4.ran = 4; log.push(4); throw { tag: 'e4', from: o4 }; } });\n\
        var o5 = { ran: 0 };\n\
        s.defer(function () { gcNow(); junk(); o5.ran = 5; log.push(5); junk(); throw { tag: 'e5', from: o5 }; });\n\
      })();\n\
      return s;\n\
    }\n";

#[test]
fn gc_inside_methods_keeps_list_values_and_the_chain() {
    gc_inside_methods(false);
}

#[test]
fn gc_inside_methods_with_the_stack_dropped() {
    gc_inside_methods(true);
}

fn gc_inside_methods(dropped: bool) {
    {
        let (mut agent, realm) = world();
        run(&mut agent, &realm, &helpers());
        run(&mut agent, &realm, FIVE);
        let start = if dropped {
            "p = fill(new AsyncDisposableStack()).disposeAsync();"
        } else {
            "var stack = fill(new AsyncDisposableStack()); p = stack.disposeAsync();"
        };
        run(&mut agent, &realm, start);
        run(
            &mut agent,
            &realm,
            "p.then(function () { settled = 'fulfilled'; }, function (r) { settled = r; }); gcNow();",
        );
        drain(&mut agent);
        drain(&mut agent);
        assert_eq!(
            text(&mut agent, &realm, "log.join()"),
            "5,4,3,2,1",
            "dropped {dropped}"
        );
        assert_eq!(
            text(&mut agent, &realm, "flat(settled)"),
            "e1:1,e2:2,e3:3,e4:4,e5:5",
            "dropped {dropped}"
        );
    }
}

/// Item 1, second shape: an Await rejection reached late (a continuation job) with a pending
/// error from the first method, a collection inside the second and a third that returns a
/// promise that settles after a collection.
#[test]
fn gc_between_rounds_with_a_pending_error() {
    let (mut agent, realm) = world();
    run(&mut agent, &realm, &helpers());
    run(
        &mut agent,
        &realm,
        "function mk(n, late) {\n\
           var o = { ran: 0 };\n\
           return function () {\n\
             gcNow(); junk(); o.ran = n; log.push(n);\n\
             var err = { tag: 'e' + n, from: o };\n\
             if (!late) throw err;\n\
             return new Promise(function (res, rej) {\n\
               Promise.resolve().then(function () { gcNow(); junk(); rej(err); });\n\
             });\n\
           };\n\
         }\n\
         p = (function () {\n\
           var s = new AsyncDisposableStack();\n\
           s.defer(mk(1, true)); s.defer(mk(2, false)); s.defer(mk(3, true)); s.defer(mk(4, true));\n\
           return s.disposeAsync();\n\
         })();\n\
         p.then(function () { settled = 'fulfilled'; }, function (r) { settled = r; });",
    );
    for _ in 0..3 {
        drain(&mut agent);
    }
    assert_eq!(text(&mut agent, &realm, "log.join()"), "4,3,2,1");
    assert_eq!(
        text(&mut agent, &realm, "flat(settled)"),
        "e1:1,e2:2,e3:3,e4:4"
    );
}

/// Item 2, the ticks: the count of the jobs of a counter chain that run before the reaction on the
/// promise of the call. The draft: each Await of an already settled promise is one job; the
/// final `Await(undefined)` happens once for a run of resources without a method (and only when
/// no method was awaited); a thenable is two jobs more (NewPromiseResolveThenableJob).
#[test]
fn ticks_between_the_call_and_the_settlement_part_a() {
    ticks_part(0);
}

#[test]
fn ticks_between_the_call_and_the_settlement_part_b() {
    ticks_part(1);
}

fn ticks_part(part: usize) {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        &"var n = 0, done, got;\n\
         function tick() { n++; if (!done) Promise.resolve().then(tick); }\n\
         function measure(make) {\n\
           n = 0; done = false;\n\
           var s = new AsyncDisposableStack();\n\
           make(s);\n\
           var p = s.disposeAsync();\n\
           var r = new Promise(function (res) { p.then(function () { done = true; res(n); }, function () { done = true; res('rejected ' + n); }); });\n\
           Promise.resolve().then(tick);\n\
           return r;\n\
         }\n\
         var thenable = { then: function (r) { r(); } };\n\
         var lateProm = Promise.resolve(); Object.defineProperty(lateProm, 'constructor', { value: Object });\n\
         var cases = {\n\
           empty: function (s) {},\n\
           nullAndUndefined: function (s) { s.use(null); s.use(undefined); },\n\
           asyncDispose: function (s) { s.use({ [Symbol.asyncDispose]() {} }); },\n\
           syncOnly: function (s) { s.use({ [Symbol.dispose]() {} }); },\n\
           syncReturnsPending: function (s) { s.use({ [Symbol.dispose]() { return new Promise(function () {}); } }); },\n\
           syncThrows: function (s) { s.use({ [Symbol.dispose]() { throw 1; } }); },\n\
           deferThenable: function (s) { s.defer(function () { return thenable; }); },\n\
           adopt: function (s) { s.adopt(1, function () {}); },\n\
           two: function (s) { s.defer(function () {}); s.defer(function () {}); },\n\
           nullFirstRun: function (s) { s.defer(function () {}); s.use(null); },\n\
           nullLastRun: function (s) { s.use(null); s.defer(function () {}); },\n\
           throwThenNull: function (s) { s.use(null); s.defer(function () { throw 1; }); },\n\
           rejectedPromise: function (s) { s.defer(function () { return Promise.reject(1); }); },\n\
           foreignCtorPromise: function (s) { s.defer(function () { return lateProm; }); },\n\
           deferNumber: function (s) { s.defer(function () { return 5; }); },\n\
           nullThenSync: function (s) { s.use(null); s.use({ [Symbol.dispose]() {} }); },\n\
         };\n\
         var results = {};\n\
         var names = Object.keys(cases).filter(function (k, i) { return i % 2 === PART; });\n\
         names.reduce(function (chain, name) {\n\
           return chain.then(function () { return measure(cases[name]); }).then(function (v) { results[name] = v; });\n\
         }, Promise.resolve());".replace("PART", &part.to_string()),
    );
    for _ in 0..4 {
        drain(&mut agent);
    }
    let shown = text(
        &mut agent,
        &realm,
        "names.map(function (k) { return k + '=' + results[k]; }).join()",
    );
    let expected: Vec<&str> = [
        "empty=0",
        "nullAndUndefined=1",
        "asyncDispose=1",
        "syncOnly=1",
        "syncReturnsPending=1",
        "syncThrows=rejected 1",
        "deferThenable=2",
        "adopt=1",
        "two=2",
        "nullFirstRun=1",
        "nullLastRun=1",
        "throwThenNull=rejected 1",
        "rejectedPromise=rejected 1",
        "foreignCtorPromise=3",
        "deferNumber=1",
        "nullThenSync=1",
    ]
    .into_iter()
    .enumerate()
    .filter(|(i, _)| i % 2 == part)
    .map(|(_, entry)| entry)
    .collect();
    assert_eq!(shown, expected.join(","));
}

/// `use` (27.4.3.7) reads the dispose method after it took the capability of the stack
/// (AddDisposableResource gets `asyncDisposableStack.[[DisposeCapability]]` at the call), so a
/// getter of `[Symbol.asyncDispose]` or, on the fallback, of `[Symbol.dispose]` that calls
/// `s.move()` hands that capability to the new stack: the resource is added to the capability
/// the new stack holds, and `t.disposeAsync()` runs it. Both getters are tried, each on a stack
/// of its own; the old stack is left with a capability that holds nothing.
#[test]
fn use_adds_to_the_capability_a_getter_moved_to_a_new_stack() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var log = [], t1, t2, done = [];\n\
         var s1 = new AsyncDisposableStack(), s2 = new AsyncDisposableStack();\n\
         var o1 = {};\n\
         Object.defineProperty(o1, Symbol.asyncDispose, { get: function () {\n\
           t1 = s1.move();\n\
           return function () { log.push('async method'); };\n\
         } });\n\
         s1.use(o1);\n\
         var o2 = {};\n\
         Object.defineProperty(o2, Symbol.asyncDispose, { get: function () { return undefined; } });\n\
         Object.defineProperty(o2, Symbol.dispose, { get: function () {\n\
           t2 = s2.move();\n\
           return function () { log.push('sync fallback'); };\n\
         } });\n\
         s2.use(o2);\n\
         s1.disposeAsync().then(function () { done.push('old 1'); });\n\
         s2.disposeAsync().then(function () { done.push('old 2'); });\n\
         t1.disposeAsync().then(function () { done.push('new 1'); });\n\
         t2.disposeAsync().then(function () { done.push('new 2'); });",
    );
    drain(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "async method,sync fallback",
        "the resources `use` added run through the stacks `move` made"
    );
    assert_eq!(
        text(&mut agent, &realm, "done.length"),
        "4",
        "every disposal fulfils"
    );
}

/// Item 2, `use`, `adopt`, `move`, and the promise: the reads of the methods, `this` of adopt, the
/// realm's prototype of `move`, a `this` that is no stack.
#[test]
fn use_adopt_move_and_this_values() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var seq = [], outcomes = []; try {\n\
         function t(f) { try { var v = f(); return typeof v; } catch (e) { return e.constructor.name; } }\n\
         var s = new AsyncDisposableStack();\n\
         var o = {};\n\
         Object.defineProperty(o, Symbol.asyncDispose, { get: function () { seq.push('get-async'); return undefined; }, configurable: true });\n\
         Object.defineProperty(o, Symbol.dispose, { get: function () { seq.push('get-sync'); return function () { seq.push('called-sync'); }; }, configurable: true });\n\
         s.use(o); seq.push('after use');\n\
         Object.defineProperty(o, Symbol.asyncDispose, { value: function () { seq.push('late-async'); }, configurable: true });\n\
         var thrower = {}; Object.defineProperty(thrower, Symbol.asyncDispose, { get: function () { throw new RangeError('g'); } });\n\
         outcomes.push('thrower:' + t(function () { return s.use(thrower); }));\n\
         outcomes.push('null-async:' + t(function () { var q = new AsyncDisposableStack(); var w = {}; w[Symbol.asyncDispose] = null; w[Symbol.dispose] = function () {}; return q.use(w); }));\n\
         outcomes.push('notcallable:' + t(function () { var q = new AsyncDisposableStack(); var w = {}; w[Symbol.asyncDispose] = 5; return q.use(w); }));\n\
         outcomes.push('nomethod:' + t(function () { var q = new AsyncDisposableStack(); return q.use({}); }));\n\
         outcomes.push('nulldispose:' + t(function () { var q = new AsyncDisposableStack(); var w = {}; w[Symbol.dispose] = null; return q.use(w); }));\n\
         outcomes.push('prim:' + t(function () { return new AsyncDisposableStack().use('str'); }));\n\
         outcomes.push('prim0:' + t(function () { return new AsyncDisposableStack().use(0); }));\n\
         outcomes.push('usenull:' + t(function () { return new AsyncDisposableStack().use(null); }));\n\
         outcomes.push('adopt-nocall:' + t(function () { return new AsyncDisposableStack().adopt(1, 2); }));\n\
         var disposedStack = new AsyncDisposableStack(); disposedStack.disposeAsync();\n\
         var readsBefore = seq.length;\n\
         var guard = { get [Symbol.asyncDispose]() { seq.push('SHOULD-NOT-READ'); } };\n\
         outcomes.push('use-disposed:' + t(function () { return disposedStack.use(guard); }));\n\
         outcomes.push('use-disposed-prim:' + t(function () { return disposedStack.use(1); }));\n\
         outcomes.push('adopt-disposed:' + t(function () { return disposedStack.adopt(1, function () {}); }));\n\
         outcomes.push('adopt-disposed-notfn:' + t(function () { return disposedStack.adopt(1, 3); }));\n\
         outcomes.push('defer-disposed-notfn:' + t(function () { return disposedStack.defer(3); }));\n\
         outcomes.push('move-disposed:' + t(function () { return disposedStack.move(); }));\n\
         outcomes.push('disposed-getter:' + disposedStack.disposed);\n\
         s.adopt('V', function (x) { 'use strict'; seq.push('adopt this=' + this + ' arg=' + x + ' argc=' + arguments.length); });\n\
         class Sub extends AsyncDisposableStack {}\n\
         var sub = new Sub(); sub.defer(function () { seq.push('moved ran'); });\n\
         var moved = sub.move();\n\
         outcomes.push('move-proto:' + (Object.getPrototypeOf(moved) === AsyncDisposableStack.prototype) + ',' + (moved instanceof Sub) + ',' + sub.disposed + ',' + moved.disposed);\n\
         var pOld = sub.disposeAsync(); var pNew = moved.disposeAsync();\n\
         var bad = [undefined, null, 1, {}, Object.create(AsyncDisposableStack.prototype), new Proxy(new AsyncDisposableStack(), {}), AsyncDisposableStack.prototype];\n\
         var badp = bad.map(function (b) { try { var r = AsyncDisposableStack.prototype.disposeAsync.call(b); return r instanceof Promise ? r : 'notpromise'; } catch (e) { return 'THREW ' + e.constructor.name; } });\n\
         var badOut = [];\n\
         badp.forEach(function (r, i) { if (typeof r === 'string') badOut[i] = r; else r.then(function () { badOut[i] = 'fulfilled'; }, function (e) { badOut[i] = 'rejected ' + e.constructor.name; }); });\n\
         var pS = s.disposeAsync();\n\
         var pAgain = s.disposeAsync(); var again;\n\
         pAgain.then(function (v) { again = 'fulfilled ' + v; }, function (e) { again = 'rejected'; });\n\
         var guardAfter = new AsyncDisposableStack(); guardAfter.disposeAsync();\n\
         seq.push('end of sync part'); } catch (e) { outcomes.push('SCRIPT THREW ' + e + ' ' + e.stack); }",
    );
    drain(&mut agent);
    drain(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "outcomes.join(' | ')"),
        "thrower:RangeError | null-async:object | notcallable:TypeError | nomethod:TypeError | \
         nulldispose:TypeError | prim:TypeError | prim0:TypeError | usenull:object | \
         adopt-nocall:TypeError | use-disposed:ReferenceError | use-disposed-prim:ReferenceError | \
         adopt-disposed:ReferenceError | adopt-disposed-notfn:ReferenceError | \
         defer-disposed-notfn:ReferenceError | move-disposed:ReferenceError | \
         disposed-getter:true | move-proto:true,false,true,false"
    );
    assert_eq!(
        text(&mut agent, &realm, "seq.join()"),
        "get-async,get-sync,after use,moved ran,adopt this=undefined arg=V argc=1,\
         end of sync part,called-sync"
    );
    assert_eq!(
        text(&mut agent, &realm, "badOut.join(' | ')"),
        "rejected TypeError | rejected TypeError | rejected TypeError | rejected TypeError | \
         rejected TypeError | rejected TypeError | rejected TypeError"
    );
    assert_eq!(text(&mut agent, &realm, "again"), "fulfilled undefined");
}

/// Item 2, errors: four failing resources in four ways, a chain in the draft's order.
#[test]
fn error_modes_chain_in_the_drafts_order() {
    let (mut agent, realm) = world();
    run(&mut agent, &realm, &helpers());
    run(
        &mut agent,
        &realm,
        "function mkr(n) { return { tag: 'e' + n, from: { ran: n } }; }\n\
         var thenThrows = { then: function () { throw mkr(1); } };\n\
         var ctorProm = Promise.resolve();\n\
         Object.defineProperty(ctorProm, 'constructor', { get: function () { throw mkr(2); } });\n\
         var s = new AsyncDisposableStack();\n\
         s.defer(function () { log.push('r1'); return thenThrows; });\n\
         s.defer(function () { log.push('r2'); return ctorProm; });\n\
         s.defer(function () { log.push('r3'); return Promise.reject(mkr(3)); });\n\
         s.defer(function () { log.push('r4'); throw mkr(4); });\n\
         p = s.disposeAsync();\n\
         p.then(function () { settled = 'fulfilled'; }, function (r) { settled = r; });",
    );
    drain(&mut agent);
    assert_eq!(text(&mut agent, &realm, "log.join()"), "r4,r3,r2,r1");
    assert_eq!(
        text(&mut agent, &realm, "flat(settled)"),
        "e1:1,e2:2,e3:3,e4:4"
    );
}

/// Item 2, re-entry: a method calls the stack being disposed, and a second stack whose promise it
/// returns.
#[test]
fn re_entry_from_a_dispose_method() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var log = [], s = new AsyncDisposableStack(), s2 = new AsyncDisposableStack(), again;\n\
         function t(f) { try { f(); return 'no throw'; } catch (e) { return e.constructor.name; } }\n\
         s.defer(function () { log.push('last'); });\n\
         s2.defer(function () { log.push('s2 a'); return Promise.resolve(); });\n\
         s2.defer(function () { log.push('s2 b'); });\n\
         s.defer(function () {\n\
           log.push('mid');\n\
           again = s.disposeAsync();\n\
           log.push(t(function () { s.use({}); }));\n\
           log.push(t(function () { s.defer(function () {}); }));\n\
           log.push(t(function () { s.adopt(1, function () {}); }));\n\
           log.push(t(function () { s.move(); }));\n\
           log.push('disposed ' + s.disposed);\n\
           return s2.disposeAsync();\n\
         });\n\
         s.defer(function () { log.push('first'); });\n\
         var p = s.disposeAsync(); var out;\n\
         p.then(function (v) { out = 'fulfilled ' + v; }, function (e) { out = 'rejected'; });",
    );
    drain(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "first,mid,ReferenceError,ReferenceError,ReferenceError,ReferenceError,disposed true,\
         s2 b,s2 a,last"
    );
    assert_eq!(text(&mut agent, &realm, "out"), "fulfilled undefined");
    run(
        &mut agent,
        &realm,
        "var againState; again.then(function (v) { againState = 'fulfilled ' + v; });",
    );
    drain(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "againState"),
        "fulfilled undefined"
    );
}

/// Item 5: the realm's shape.
#[test]
fn realm_shape_of_the_prototype() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var P = AsyncDisposableStack.prototype;\n\
         function d(o, k) {\n\
           var x = Object.getOwnPropertyDescriptor(o, k);\n\
           if (!x) return 'none';\n\
           var parts = ['value' in x ? 'data' : 'accessor', 'w' + x.writable, 'e' + x.enumerable, 'c' + x.configurable];\n\
           return parts.join('');\n\
         }\n\
         function fn(f) { return f.name + '/' + f.length; }\n\
         var names = Object.getOwnPropertyNames(P).sort().join();\n\
         var syms = Object.getOwnPropertySymbols(P).map(function (s) { return s.description; }).join();\n\
         var getter = Object.getOwnPropertyDescriptor(P, 'disposed');\n\
         var shape = [\n\
           names, syms,\n\
           d(P, 'adopt'), d(P, 'constructor'), d(P, 'defer'), d(P, 'disposeAsync'), d(P, 'disposed'), d(P, 'move'), d(P, 'use'),\n\
           d(P, Symbol.asyncDispose), d(P, Symbol.toStringTag), d(AsyncDisposableStack, 'prototype'), d(globalThis, 'AsyncDisposableStack'),\n\
           fn(P.adopt), fn(P.defer), fn(P.disposeAsync), fn(P.move), fn(P.use), fn(AsyncDisposableStack), fn(getter.get),\n\
           String(getter.set), P.constructor === AsyncDisposableStack, P[Symbol.asyncDispose] === P.disposeAsync,\n\
           P[Symbol.toStringTag], Object.getPrototypeOf(P) === Object.prototype, Object.getPrototypeOf(AsyncDisposableStack) === Function.prototype,\n\
           P.disposeAsync.hasOwnProperty('prototype'), Object.getPrototypeOf(P.disposeAsync) === Function.prototype,\n\
           (function () { try { new P.disposeAsync(); return 'constructed'; } catch (e) { return e.constructor.name; } })(),\n\
           (function () { try { AsyncDisposableStack(); return 'called'; } catch (e) { return e.constructor.name; } })(),\n\
           (function () { try { return P.disposed; } catch (e) { return e.constructor.name; } })(),\n\
           Object.prototype.toString.call(new AsyncDisposableStack()),\n\
           (function () { function F() {} F.prototype = 1; var o = Reflect.construct(AsyncDisposableStack, [], F); return Object.getPrototypeOf(o) === P; })(),\n\
           (function () { function F() {} var o = Reflect.construct(AsyncDisposableStack, [], F); return Object.getPrototypeOf(o) === F.prototype; })(),\n\
           (function () { class S extends AsyncDisposableStack {} var s = new S(); return (s instanceof S) + ',' + (s.disposed); })(),\n\
           (function () { try { new AsyncDisposableStack(1, 2); return 'ok'; } catch (e) { return e.constructor.name; } })(),\n\
           (function () { try { Reflect.construct(AsyncDisposableStack, [], Math.max); return 'ok'; } catch (e) { return e.constructor.name; } })(),\n\
         ];",
    );
    let shown = text(&mut agent, &realm, "shape.join(' ; ')");
    assert_eq!(
        shown,
        "adopt,constructor,defer,disposeAsync,disposed,move,use ; Symbol.asyncDispose,Symbol.toStringTag ; \
         datawtrueefalsectrue ; datawtrueefalsectrue ; datawtrueefalsectrue ; datawtrueefalsectrue ; \
         accessorwundefinedefalsectrue ; datawtrueefalsectrue ; datawtrueefalsectrue ; \
         datawtrueefalsectrue ; datawfalseefalsectrue ; datawfalseefalsecfalse ; datawtrueefalsectrue ; \
         adopt/2 ; defer/1 ; disposeAsync/0 ; move/0 ; use/1 ; AsyncDisposableStack/0 ; get disposed/0 ; \
         undefined ; true ; true ; AsyncDisposableStack ; true ; true ; false ; true ; TypeError ; TypeError ; \
         TypeError ; [object AsyncDisposableStack] ; true ; true ; true,false ; ok ; TypeError",
    );
}

/// Item 3: a termination in the PromiseResolve of an await (a `constructor` getter that loops):
/// the promise stays pending, no further method runs in a later entry.
#[test]
fn termination_in_the_await_promise_resolve() {
    let mut steps = limits();
    steps.steps_per_entry = LOOP_BUDGET;
    let (mut agent, realm) = world_with(steps);
    run(
        &mut agent,
        &realm,
        "var bumped = 0, p0 = Promise.resolve();\n\
         Object.defineProperty(p0, 'constructor', { get: function () { for (;;) {} } });\n\
         var s = new AsyncDisposableStack();\n\
         s.defer(function () { bumped++; });\n\
         s.defer(function () { return p0; });",
    );
    let outcome = eval(&mut agent, &realm, "var p = s.disposeAsync(); p;");
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::StepBudget)),
        "{outcome:?}"
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(text(&mut agent, &realm, "bumped"), "0");
    drain(&mut agent);
    drain(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "bumped + ' ' + s.disposed"),
        "0 true"
    );

    // The same inside a job: the first method answers a promise, the continuation calls the second,
    // whose result's `constructor` getter loops.
    let (mut agent, realm) = world_with({
        let mut steps = limits();
        steps.steps_per_entry = LOOP_BUDGET;
        steps
    });
    run(
        &mut agent,
        &realm,
        "var bumped = 0, p0 = Promise.resolve();\n\
         Object.defineProperty(p0, 'constructor', { get: function () { for (;;) {} } });\n\
         var s = new AsyncDisposableStack();\n\
         s.defer(function () { bumped++; });\n\
         s.defer(function () { return p0; });\n\
         s.defer(function () { return Promise.resolve(); });",
    );
    let promise = run(&mut agent, &realm, "var p = s.disposeAsync(); p;");
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Pending)
    ));
    assert_eq!(terminated(&mut agent), Termination::StepBudget);
    assert_eq!(agent.state(), AgentState::Alive);
    drain(&mut agent);
    drain(&mut agent);
    assert_eq!(text(&mut agent, &realm, "bumped"), "0");
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Pending)
    ));
}

/// Item 3: a termination out of a round of the core, in a job, leaves the promise of the call
/// pending (not rejected): the first method answers a promise, the continuation's round calls a
/// method that loops.
#[test]
fn termination_in_a_round_of_a_job_leaves_the_promise_pending() {
    let mut steps = limits();
    steps.steps_per_entry = LOOP_BUDGET;
    let (mut agent, realm) = world_with(steps);
    run(
        &mut agent,
        &realm,
        "var bumped = 0, s = new AsyncDisposableStack();\n\
         s.defer(function () { bumped++; });\n\
         s.defer(function () { for (;;) {} });\n\
         s.defer(function () { return Promise.resolve(); });",
    );
    let promise = run(&mut agent, &realm, "var p = s.disposeAsync(); p;");
    assert_eq!(terminated(&mut agent), Termination::StepBudget);
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Pending)
    ));
    drain(&mut agent);
    assert_eq!(text(&mut agent, &realm, "bumped"), "0");
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Pending)
    ));
}

/// Item 3: an interrupt raised by a method that answers a promise: the interrupt ends an entry,
/// the promise stays pending, the method after it never runs.
#[test]
fn interrupt_between_two_rounds() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var bumped = 0, p;\n\
         var s = new AsyncDisposableStack();\n\
         s.defer(function () { bumped++; });\n\
         s.defer(function () { bumped += 10; });\n\
         s.defer(function () { interruptNow(); return Promise.resolve(); });",
    );
    let first = eval(&mut agent, &realm, "p = s.disposeAsync(); 1;");
    let ended_in_call = matches!(first, HostOutcome::Terminated(Termination::Interrupted));
    if !ended_in_call {
        assert!(matches!(first, HostOutcome::Normal(_)), "{first:?}");
        assert_eq!(terminated(&mut agent), Termination::Interrupted);
    }
    for _ in 0..2 {
        drain(&mut agent);
    }
    assert_eq!(text(&mut agent, &realm, "bumped"), "0");
    assert_eq!(agent.state(), AgentState::Alive);
}

/// Item 3: a memory budget reached inside a dispose method ends the run; the later method never
/// runs.
#[test]
fn memory_budget_inside_a_method() {
    let realm_bytes = {
        let (agent, _realm) = world();
        agent.heap_bytes().unwrap()
    };
    let mut memory = limits();
    memory.memory_bytes = realm_bytes + (1 << 20);
    let (mut agent, realm) = world_with(memory);
    run(
        &mut agent,
        &realm,
        "var bumped = 0;\n\
         var s = new AsyncDisposableStack();\n\
         s.defer(function () { bumped++; });\n\
         s.defer(function () { var a = []; for (var n = 1024; ; n = n * 2) a.push('x'.repeat(n)); });",
    );
    let outcome = eval(&mut agent, &realm, "var p = s.disposeAsync(); 1;");
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::MemoryBudget)),
        "{outcome:?}"
    );
    assert_eq!(text(&mut agent, &realm, "bumped"), "0");
    drain(&mut agent);
    assert_eq!(text(&mut agent, &realm, "bumped"), "0");
}

/// Item 3: a stack of 10,000 resources under a step budget ends in `Terminated(StepBudget)` in the
/// call, and every byte of the list is credited when the progress drops: the live bytes after a
/// collection are those before the call.
#[test]
fn ten_thousand_resources_end_in_the_step_budget_and_credit_the_list() {
    // Not run with a collection at every safe point: 100 entries of setup are over the 2 s bound
    // there, and the property (a step budget) does not depend on the collector.
    if cfg!(feature = "collect-every-safe-point") {
        return;
    }
    let (count, budget, per_entry): (u32, u64, u32) = (10_000, 9_000, 100);
    let mut steps = limits();
    steps.steps_per_entry = budget;
    let (mut agent, realm) = world_with(steps);
    run(&mut agent, &realm, "var bumped = 0, s, p;");
    let round = |agent: &mut Agent<TestHost>, realm: &Realm| {
        run(agent, realm, "s = new AsyncDisposableStack();");
        for _ in 0..(count / per_entry) {
            run(
                agent,
                realm,
                &format!("for (var i = 0; i < {per_entry}; i++) s.use(null);"),
            );
        }
        let outcome = eval(agent, realm, "p = s.disposeAsync(); 1;");
        assert!(
            matches!(outcome, HostOutcome::Terminated(Termination::StepBudget)),
            "{outcome:?}"
        );
        let spent = agent.last_entry_steps().unwrap();
        assert!(spent <= budget, "{spent}");
        run(agent, realm, "s = undefined; p = undefined;");
        agent.collect().unwrap();
        agent.live_bytes().unwrap()
    };
    let first = round(&mut agent, &realm);
    let second = round(&mut agent, &realm);
    assert_eq!(first, second);
    assert_eq!(agent.state(), AgentState::Alive);
}

/// Item 3: the same for a termination inside a method (the progress is out of the box and the `?`
/// drops it): live bytes after dropping the references are the same after a second round.
#[test]
fn termination_in_a_method_credits_the_progress() {
    credits(false);
}

#[test]
fn termination_in_a_job_credits_the_progress() {
    credits(true);
}

fn credits(in_job: bool) {
    let mut steps = limits();
    steps.steps_per_entry = LOOP_BUDGET;
    let (mut agent, realm) = world_with(steps);
    run(&mut agent, &realm, "var s, p;");
    let round = |agent: &mut Agent<TestHost>, realm: &Realm, in_job: bool| {
        let resources = if cfg!(feature = "collect-every-safe-point") {
            3
        } else {
            40
        };
        run(
            agent,
            realm,
            &format!(
                "s = new AsyncDisposableStack();\n\
                 for (var i = 0; i < {resources}; i++) s.use({{ [Symbol.asyncDispose]() {{}} }});\n\
                 s.defer(function () {{ for (;;) {{}} }});"
            ),
        );
        if in_job {
            run(
                agent,
                realm,
                "s.defer(function () { return Promise.resolve(); });",
            );
            run(agent, realm, "p = s.disposeAsync(); 1;");
            assert_eq!(terminated(agent), Termination::StepBudget);
        } else {
            let outcome = eval(agent, realm, "p = s.disposeAsync(); 1;");
            assert!(
                matches!(outcome, HostOutcome::Terminated(Termination::StepBudget)),
                "{outcome:?}"
            );
        }
        run(agent, realm, "s = undefined; p = undefined;");
        agent.collect().unwrap();
        agent.live_bytes().unwrap()
    };
    let first = round(&mut agent, &realm, in_job);
    let second = round(&mut agent, &realm, in_job);
    assert_eq!(first, second, "in_job {in_job}");
}

/// Item 4: two calls on two stacks interleaved by awaits keep their own progress.
#[test]
fn two_interleaved_disposals_keep_their_own_progress() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var log = [];\n\
         function mk(name, k) { var s = new AsyncDisposableStack();\n\
           for (var i = 1; i <= k; i++) (function (i) { s.defer(function () { gcNow(); log.push(name + i); return Promise.resolve(); }); })(i);\n\
           return s; }\n\
         var a = mk('a', 3), b = mk('b', 3);\n\
         var pa = a.disposeAsync(), pb = b.disposeAsync();\n\
         a = undefined; b = undefined;",
    );
    drain(&mut agent);
    assert_eq!(text(&mut agent, &realm, "log.join()"), "a3,b3,a2,b2,a1,b1");
}

/// Item 4/3: `Limits::min_stack_bytes` through `disposeAsync`: a function that disposes a stack
/// whose method is itself re-enters through the call of the dispose method, until the re-entry
/// limit, on seven eighths of the promised stack in a child process. The `RangeError` at the
/// limit is a throw of that method: it rejects the promise of the deepest call.
#[test]
fn dispose_async_re_enters_on_the_promised_stack() {
    fn body() {
        // Every safe point collects in the other mode and traces each activation, so the cost
        // grows with the square of the depth: half the depth reaches the same limit there.
        let depth = if cfg!(feature = "collect-every-safe-point") {
            BUILTINS_REENTRY / 2
        } else {
            BUILTINS_REENTRY
        };
        let (mut agent, realm) = stack_agent(depth);
        let outcome = eval(
            &mut agent,
            &realm,
            "var n = 0, ps = [], errs = [], thrown = [];\n\
             function f() {\n\
               n++;\n\
               try {\n\
                 var s = new AsyncDisposableStack();\n\
                 s.defer(f);\n\
                 ps.push(s.disposeAsync());\n\
               } catch (e) { thrown.push(e); }\n\
             }\n\
             f();",
        );
        assert!(matches!(outcome, HostOutcome::Normal(_)), "{outcome:?}");
        run(
            &mut agent,
            &realm,
            "ps.forEach(function (p) { p.then(null, function (e) { errs.push(e); }); });",
        );
        drain(&mut agent);
        assert_eq!(
            text(
                &mut agent,
                &realm,
                "n + ' ' + ps.length + ' ' + errs.map(String) + ' ' + thrown.map(String)"
            ),
            format!("{0} {0} RangeError: reentry_depth exceeded ", depth + 1),
            "n, promises, rejections, sync throws"
        );
    }
    let stack = stack_with_room(stack_limits(BUILTINS_REENTRY));
    on_bounded_stack(
        test_path!("dispose_async_re_enters_on_the_promised_stack"),
        stack,
        body,
    )
    .unwrap();
}
