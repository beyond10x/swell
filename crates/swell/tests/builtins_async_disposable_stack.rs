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

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval, eval_text};
use swell::{
    Agent, AgentState, CheckpointReport, Completion, Cx, HostCall, Outcome as HostOutcome,
    PromiseState, Realm, Root, Termination, Value,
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
fn world(steps: u64) -> (Agent<TestHost>, Realm) {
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
    let (mut agent, realm) = world(STEP_BUDGET);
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
    let (mut agent, realm) = world(limits().steps_per_entry);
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
    let (mut agent, realm) = world(limits().steps_per_entry);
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
