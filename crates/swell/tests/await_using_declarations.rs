//! `await using` declarations (ECMA-262 `#sec-let-and-const-declarations-runtime-semantics-
//! evaluation`, AwaitUsingDeclaration; `#sec-disposeresources` with the hint `async-dispose`,
//! `#sec-adddisposableresource`, `#sec-getdisposemethod`): a scope that holds one is a `try` with a
//! `finally` whose exit is a loop in bytecode over `Await` (`docs/design/engine.md`, section 3,
//! "Explicit resource management"): the progress of the disposal (`DisposalProgress` of
//! `ops/disposal.rs`) lives in the scope's `Entry::Resources`, across the awaits, where the
//! collector traces it. The behaviour of the clauses is held by test262; the tests here hold what
//! it does not: the termination rule HOST-283 for the asynchronous exit, the tail rule (15.10.2, Note 3),
//! a collection while the disposal waits, the rejection of a throw of the await itself, the
//! jobs each kind of resource costs, the steps of a round, and the credit of the progress at every
//! exit, and the places the scope is opened in (a catch body, a finally body, the heads of
//! `for`, `for`-`of` and `for await`). Written by `story:await-using-declarations-run`. Run also
//! with the feature `collect-every-safe-point`.
//!
//! Two changes of the code that no script can turn red are equivalent, and no test is bent to
//! catch them: dropping the progress at the end of the disposal (`DisposeAsyncNext`, the `Done`
//! answer) before the scope's entry leaves the stack changes only when the same bytes are
//! credited, which every test of the heap reads after the scope has ended; and the tail-call
//! blocker `resources_open` raises and `resources_close` lowers is a second guard, since the
//! `Control::Finally` the open pushes already ends the tail position of every call in the scope
//! (`swell_compiler`, `tail.rs`). The reason the `Await` of the loop is guarded from `awaited` to
//! `resume` and not from the loop's head is in `resources.rs`.
#![cfg(test)]

use std::cell::RefCell;

use crate::modules;
use crate::support;

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval, eval_text, parse};
use swell::{
    Agent, AgentState, CheckpointReport, Completion, Cx, HostCall, InterruptHandle,
    Outcome as HostOutcome, PromiseState, Realm, Root, Termination, Value,
};

/// The step budget of the termination test: room for its setup script, and few enough steps that
/// the loop which spends it stays cheap with a collection at every safe point.
const STEP_BUDGET: u64 = if cfg!(feature = "collect-every-safe-point") {
    500
} else {
    5_000
};

/// The host function `gcNow`: it asks for a collection at the next safe point.
fn gc_now(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

thread_local! {
    static INTERRUPT: RefCell<Option<InterruptHandle>> = const { RefCell::new(None) };
}

/// The host function `interruptNow`: interrupts the running entry from inside it, on this thread.
fn interrupt_now(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    INTERRUPT.with(|slot| {
        if let Some(handle) = slot.borrow().as_ref() {
            handle.interrupt();
        }
    });
    Ok(Value::Undefined)
}

/// An agent of the test host with `limits` and a realm whose globals `gcNow` and `interruptNow`
/// are the host functions of this file.
fn world_with(limits: swell::Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    INTERRUPT.with(|slot| *slot.borrow_mut() = Some(agent.interrupt_handle()));
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "gcNow", 0, gc_now, false);
    define_function(&mut agent, &realm, "interruptNow", 0, interrupt_now, false);
    (agent, realm)
}

fn world() -> (Agent<TestHost>, Realm) {
    world_with(limits())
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
fn report(promise_jobs: u64) -> CheckpointReport {
    CheckpointReport {
        promise_jobs,
        host_microtasks: 0,
    }
}

/// Whether the promise `root` is pending.
fn pending(agent: &mut Agent<TestHost>, root: &Root) -> bool {
    matches!(agent.promise_state(root), Ok(PromiseState::Pending))
}

/// HOST-283 for the asynchronous exit, in three of its forms. A function with three `await using`
/// bindings is run with a method for each; a termination in a method ends the run, the methods
/// after it never run (a second entry reads the global the other two would bump: 0), and no
/// `catch` or `finally` block of the program runs.
///
/// First, the method disposed first loops until the step budget ends the entry in the call
/// itself. Second, the method disposed first answers a promise, the one after it is called by
/// the job that continues the await and loops until the budget ends the checkpoint in
/// `Terminated(StepBudget)`: the promise of the call, recorded in a global, is still pending
/// after that and after a later checkpoint, which runs no job. Third, an interrupt raised by a
/// host function inside the method (which then loops on, or returns at once) ends the entry.
#[test]
fn a_termination_in_an_await_using_disposal_runs_no_further_method() {
    let source = |first: &str, second: &str| {
        format!(
            "var n = 0, log = [], caught = 0; \
             async function f() {{ \
                 try {{ \
                     await using a = {{ [Symbol.asyncDispose]() {{ n++; }} }}; \
                     await using b = {{ [Symbol.asyncDispose]() {{ log.push('b'); {second} }} }}; \
                     await using c = {{ [Symbol.asyncDispose]() {{ log.push('c'); {first} }} }}; \
                 }} catch (e) {{ caught = 100; }} finally {{ caught = 200; }} \
             }}"
        )
    };
    let (mut agent, realm) = world_with({
        let mut small = limits();
        small.steps_per_entry = STEP_BUDGET;
        small
    });
    run(&mut agent, &realm, &source("for (;;) {}", "n += 10;"));
    assert_eq!(
        eval_text(&mut agent, &realm, "f();"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.last_entry_steps(), Ok(STEP_BUDGET));
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(
        text(&mut agent, &realm, "n + ' ' + log + ' ' + caught"),
        "0 c 0"
    );

    let (mut agent, realm) = world_with({
        let mut small = limits();
        small.steps_per_entry = STEP_BUDGET;
        small
    });
    run(
        &mut agent,
        &realm,
        &source("return Promise.resolve();", "for (;;) {}"),
    );
    let promise = run(&mut agent, &realm, "var p = f(); p;");
    assert_eq!(text(&mut agent, &realm, "log"), "c");
    assert!(pending(&mut agent, &promise));
    assert_eq!(terminated(&mut agent), Termination::StepBudget);
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(
        text(&mut agent, &realm, "n + ' ' + log + ' ' + caught"),
        "0 c,b 0"
    );
    assert!(pending(&mut agent, &promise));
    assert_eq!(normal(&mut agent), report(0));
    assert_eq!(text(&mut agent, &realm, "n"), "0");
    assert!(pending(&mut agent, &promise));

    for tail in ["interruptNow(); for (;;) {}", "interruptNow();"] {
        let mut unbounded = limits();
        unbounded.steps_per_entry = u64::MAX;
        let (mut agent, realm) = world_with(unbounded);
        run(&mut agent, &realm, &source(tail, "n += 10;"));
        assert_eq!(
            eval_text(&mut agent, &realm, "f();"),
            Outcome::Terminated(Termination::Interrupted),
            "{tail}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
        assert_eq!(
            text(&mut agent, &realm, "n + ' ' + log + ' ' + caught"),
            "0 c 0",
            "{tail}"
        );
        INTERRUPT.with(|slot| *slot.borrow_mut() = None);
    }
}

/// 15.10.2, Note 3: a call in `return f()` inside a block with an `await using`
/// declaration is not a tail call, since the disposal runs after the call returns. In a strict
/// async function the log reads `f` then `dispose` for each call (a tail call would dispose first),
/// and the promise of the call is fulfilled with
/// the value of `f`; the same in a nested block and in a `for`-`of` body.
#[test]
fn a_return_of_a_call_in_a_block_with_await_using_is_not_a_tail_call() {
    let (mut agent, realm) = world();
    let setup = "\"use strict\"; var log = [], out = []; \
        function f() { log.push('f'); return 41; } \
        function r() { return { async [Symbol.asyncDispose]() { log.push('dispose'); } }; } \
        async function g() { await using x = r(); return f(); } \
        async function h() { { await using x = r(); { return f() + 1; } } } \
        async function k() { for (const v of [1]) { await using x = r(); return f(); } } \
        g().then(function (v) { out.push('g' + v); }); \
        h().then(function (v) { out.push('h' + v); }); \
        k().then(function (v) { out.push('k' + v); }); \
        0;";
    run(&mut agent, &realm, setup);
    assert_eq!(
        text(&mut agent, &realm, "log"),
        "f,dispose,f,dispose,f,dispose"
    );
    normal(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log + ' ' + out"),
        "f,dispose,f,dispose,f,dispose g41,h42,k41"
    );
}

/// A disposal that waits holds what it has not disposed yet and what it has made. Part one: an
/// async generator suspended at a `yield` inside an `await using` scope, the script's other
/// references dropped, `collect()`, then `return('ret')` disposes through an await that a
/// collection hits too. Part two: an async function suspended inside the await of a dispose
/// method, in a block whose bindings only a closure that is gone had captured, so that the
/// resources are referenced from the scope's list alone; the error the first method rejects with
/// is a fresh object that only the pending completion of the disposal holds; `collect()` runs
/// while the first promise is pending, a method asks for a collection, and the last method
/// throws over the pending error. The methods ran once each and the SuppressedError has the
/// objects.
#[test]
fn a_suspended_async_generator_in_an_await_using_scope_survives_collect() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var log = [], out = [], release, it, p;\n\
         (function () {\n\
           async function* g() {\n\
             await using r = { tag: 'g', async [Symbol.asyncDispose]() { gcNow(); log.push('g ' + this.tag); } };\n\
             yield 1;\n\
             log.push('unreached');\n\
           }\n\
           it = g();\n\
           it.next();\n\
         })();\n\
         0;",
    );
    normal(&mut agent);
    assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
    assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
    run(
        &mut agent,
        &realm,
        "it.return('ret').then(function (v) { out.push('g ' + v.value + v.done); }); 0;",
    );
    assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
    normal(&mut agent);
    assert_eq!(text(&mut agent, &realm, "log + ' ' + out"), "g g g rettrue");

    let promise = run(
        &mut agent,
        &realm,
        "log = []; out = [];\n\
         p = (function () {\n\
           async function f() {\n\
             {\n\
               await using a = { tag: 'a', async [Symbol.asyncDispose]() {\n\
                 gcNow(); log.push('a ' + this.tag); throw { tag: 'ea' }; } };\n\
               await using b = { tag: 'b', async [Symbol.asyncDispose]() {\n\
                 gcNow(); log.push('b ' + this.tag); await new Promise(function (r) { release = r; }); } };\n\
               await using c = { tag: 'c', [Symbol.asyncDispose]() {\n\
                 log.push('c ' + this.tag); return Promise.reject({ tag: 'ec' }); } };\n\
               (function () { return a + b + c; });\n\
             }\n\
           }\n\
           return f();\n\
         })();\n\
         p.then(null, function (e) { out.push(e); });\n\
         p;",
    );
    assert_eq!(text(&mut agent, &realm, "log"), "c c");
    assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
    normal(&mut agent);
    assert_eq!(text(&mut agent, &realm, "log"), "c c,b b");
    assert!(pending(&mut agent, &promise));
    assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
    run(&mut agent, &realm, "release(); 0;");
    assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
    normal(&mut agent);
    assert_eq!(text(&mut agent, &realm, "log"), "c c,b b,a a");
    assert!(matches!(
        agent.promise_state(&promise),
        Ok(PromiseState::Rejected(_))
    ));
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "(function (e) { return [e instanceof SuppressedError, e.error.tag, e.suppressed.tag].join(); })(out[0])"
        ),
        "true,ea,ec"
    );
}

/// A throw of the PromiseResolve of the await of a method's result (a promise with an own
/// accessor `constructor` that throws `E`) is a rejection of that resource's disposal: the
/// disposal goes on with the next resource, and the error is folded into the pending one. The
/// function has two `await using` bindings; the second declared is disposed first and answers
/// that promise, the first throws `F`: the function's promise is rejected with a SuppressedError
/// whose `error` is `F` and whose `suppressed` is `E`, the first method ran once, and the
/// `catch` and `finally` blocks around the function's other work never saw `E` (the scope is the
/// function body). With the throwing await as the only resource the promise is rejected with `E`.
#[test]
fn a_throw_of_the_await_of_a_disposal_is_a_rejection_of_that_resource() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var log = [], seen = [], E = { tag: 'E' }, F = { tag: 'F' }, settled = [];\n\
         var bad = Promise.resolve();\n\
         Object.defineProperty(bad, 'constructor', { get() { seen.push('get'); throw E; } });\n\
         async function two() {\n\
           await using a = { [Symbol.asyncDispose]() { log.push('a'); throw F; } };\n\
           await using b = { [Symbol.asyncDispose]() { log.push('b'); return bad; } };\n\
         }\n\
         async function one() {\n\
           await using b = { [Symbol.asyncDispose]() { log.push('one'); return bad; } };\n\
         }\n\
         two().then(null, function (e) { settled.push(e); });\n\
         one().then(null, function (e) { settled.push(e); });\n\
         0;",
    );
    normal(&mut agent);
    assert_eq!(text(&mut agent, &realm, "log"), "b,a,one");
    assert_eq!(text(&mut agent, &realm, "seen"), "get,get");
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "[settled.length, settled[0] instanceof SuppressedError, settled[0].error === F, \
             settled[0].suppressed === E, settled[1] === E].join()"
        ),
        "2,true,true,true,true"
    );
}

/// The jobs between the call of an async function and the settlement of its promise, which the
/// kinds of resource cost (`#sec-adddisposableresource` step 1.b, `#sec-getdisposemethod`): a
/// resource of `null` or `undefined` still costs one Await, and several of them together cost
/// one; the sync `@@dispose` used when there is no `@@asyncDispose` is wrapped and its promise
/// awaited, one job and the promise of the call is pending until it runs; an async method one; a
/// thenable two; two async methods two. A scope with only `using` declarations awaits nothing:
/// the promise of the call is fulfilled when the call returns, no job runs. A scope with both
/// takes the asynchronous closing, in either order of the declarations, and awaits once.
#[test]
fn await_using_costs_one_await_for_a_resource_with_no_method_and_awaits_the_sync_fallback() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var log = [], results = [];\n\
         function sync(n) { return { [Symbol.dispose]() { log.push(n); } }; }\n\
         function asy(n) { return { async [Symbol.asyncDispose]() { log.push(n); } }; }\n\
         var thenable = { then(resolve) { resolve(); } };\n\
         async function none() { }\n\
         async function nulls() { await using x = null; }\n\
         async function undefineds() { await using x = undefined; }\n\
         async function several() { await using x = null, y = undefined, z = null; }\n\
         async function fallback() { await using x = sync('fallback'); }\n\
         async function method() { await using x = asy('method'); }\n\
         async function thenables() { await using x = { [Symbol.asyncDispose]() { log.push('thenable'); return thenable; } }; }\n\
         async function twice() { await using x = asy('x'); await using y = asy('y'); }\n\
         async function syncOnly() { using x = sync('syncOnly'); }\n\
         async function syncThenNull() { using x = sync('syncThenNull'); await using y = null; }\n\
         async function nullThenSync() { await using x = null; using y = sync('nullThenSync'); }\n\
         async function mixed() { using a = sync('a'); await using b = asy('b'); using c = sync('c'); }\n\
         0;",
    );
    // the jobs each function costs, and whether the promise of the call is pending when the call
    // returns
    for (name, jobs, pending_after_call) in [
        ("none", 0, false),
        ("nulls", 1, true),
        ("undefineds", 1, true),
        ("several", 1, true),
        ("fallback", 1, true),
        ("method", 1, true),
        ("thenables", 2, true),
        ("twice", 2, true),
        ("syncOnly", 0, false),
        ("syncThenNull", 1, true),
        ("nullThenSync", 1, true),
        ("mixed", 1, true),
    ] {
        let promise = run(&mut agent, &realm, &format!("{name}();"));
        assert_eq!(pending(&mut agent, &promise), pending_after_call, "{name}");
        assert_eq!(normal(&mut agent), report(jobs), "{name}");
        assert!(
            matches!(
                agent.promise_state(&promise),
                Ok(PromiseState::Fulfilled(_))
            ),
            "{name}"
        );
    }
    assert_eq!(
        text(&mut agent, &realm, "log"),
        "fallback,method,thenable,y,x,syncOnly,syncThenNull,nullThenSync,c,b,a"
    );
}

/// The order of a scope that holds both kinds: the declarations are disposed in reverse order,
/// the methods of `using` with no await of their own, and the log reads the methods in order with
/// the awaits between them. The same for a `for`-`of` head (each pass a scope), a `for` head, an
/// async arrow function and an async generator.
#[test]
fn await_using_disposes_in_reverse_order_in_every_place_of_an_async_body() {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var log = [], out = [];\n\
         function res(n, fail) { return { async [Symbol.asyncDispose]() { log.push(n); if (fail) throw n; } }; }\n\
         function syn(n) { return { [Symbol.dispose]() { log.push(n); } }; }\n\
         async function f() { using a = syn('a'); await using b = res('b'); using c = syn('c'); await using d = res('d'); log.push('body'); return 'f'; }\n\
         var g = async () => { await using a = res('ga'); await using b = res('gb'); log.push('arrow'); };\n\
         async function h() { for (await using x of [res('x1'), res('x2')]) { log.push('pass'); } }\n\
         async function i() { for (await using x = res('i1'), y = res('i2'); log.length < 100; ) { log.push('loop'); break; } }\n\
         async function j() { for (await using x of [res('j1'), res('j2')]) { log.push('pass'); continue; } }\n\
         async function k() { for (await using x of [res('k1'), res('k2')]) { log.push('pass'); break; } }\n\
         async function* m() { await using a = res('m1'); yield 1; log.push('m after'); await using b = res('m2'); return 'm'; }\n\
         async function n() { try { await using a = res('na', true); throw 'body'; } catch (e) { return e; } }\n\
         async function q() { await using a = res('qa', true); await using b = res('qb', true); }\n\
         var seq = f().then(function (v) { out.push(v); log.push('|'); return g(); })\n\
           .then(function () { log.push('|'); return h(); })\n\
           .then(function () { log.push('|'); return i(); })\n\
           .then(function () { log.push('|'); return j(); })\n\
           .then(function () { log.push('|'); return k(); })\n\
           .then(function () { log.push('|'); var it = m(); return it.next().then(function () { return it.next(); }).then(function (v) { out.push(v.value + v.done); }); })\n\
           .then(function () { log.push('|'); return n(); })\n\
           .then(function (v) { out.push(v.error + ' ' + v.suppressed); log.push('|'); return q(); })\n\
           .then(null, function (e) { out.push(e.error + ' ' + e.suppressed); });\n\
         0;",
    );
    normal(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "log.join()"),
        "body,d,c,b,a,|,arrow,gb,ga,|,pass,x1,pass,x2,|,loop,i2,i1,|,pass,j1,pass,j2,|,pass,k1,|,\
         m after,m2,m1,|,na,|,qb,qa"
    );
    assert_eq!(
        text(&mut agent, &realm, "out.join('|')"),
        "f|mtrue|na body|qa qb"
    );
}

/// The top of a module: an `await using` declaration at the top level makes the body asynchronous
/// ([[HasTLA]]); the methods run in reverse order after the last statement, each result awaited,
/// and the module's promise stays pending until the last await; a rejection of a method over a
/// throw of the body rejects the promise with a SuppressedError.
#[test]
fn await_using_at_the_top_of_a_module_disposes_after_the_last_statement() {
    let (mut agent, realm) = modules::agent();
    modules::define_note(&mut agent, &realm);
    let root = modules::loaded(
        &mut agent,
        &realm,
        &[],
        "await using a = { async [Symbol.asyncDispose]() { note('a'); } }; \
         await using b = { [Symbol.dispose]() { note('b'); } }; \
         note('body');",
    );
    modules::link(&mut agent, &root);
    let evaluated = modules::evaluate(&mut agent, &root);
    assert_eq!(modules::loader(&mut agent).notes, ["body", "b"]);
    assert_eq!(modules::promise(&mut agent, &realm, &evaluated), "Pending");
    assert!(matches!(
        agent.perform_microtask_checkpoint(),
        Ok(HostOutcome::Normal(_))
    ));
    assert_eq!(modules::loader(&mut agent).notes, ["body", "b", "a"]);
    assert_eq!(
        modules::promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );

    let (mut agent, realm) = modules::agent();
    modules::define_note(&mut agent, &realm);
    let root = modules::loaded(
        &mut agent,
        &realm,
        &[],
        "await using a = { async [Symbol.asyncDispose]() { note('a'); throw 1; } }; \
         throw new RangeError('body');",
    );
    modules::link(&mut agent, &root);
    let evaluated = modules::evaluate(&mut agent, &root);
    assert!(matches!(
        agent.perform_microtask_checkpoint(),
        Ok(HostOutcome::Normal(_))
    ));
    assert_eq!(modules::loader(&mut agent).notes, ["a"]);
    assert_eq!(
        modules::promise(&mut agent, &realm, &evaluated),
        "Rejected(SuppressedError)"
    );
}

/// The steps of a round of the disposal loop: a function with `n` declarations of `null`, run
/// as far as its one await, costs a fixed number of steps and a number for each declaration,
/// which holds the declaration's own instructions and the one step the core charges for the
/// round of that resource (`dispose_async_rounds`). Three declarations against one cost twice
/// [`STEPS_PER_NULL`] more; with the round's step uncharged the difference is two less.
#[test]
fn the_steps_of_a_round_of_the_await_using_loop_are_charged() {
    let steps_of = |count: usize| {
        let mut agent = agent_with(limits()).unwrap();
        let realm = realm(&mut agent);
        let declarations = (0..count)
            .map(|i| format!("await using x{i} = null;"))
            .collect::<String>();
        let source = format!("async function f() {{ {declarations} }} f();");
        run(&mut agent, &realm, &source);
        agent.last_entry_steps().unwrap()
    };
    let (one, three) = (steps_of(1), steps_of(3));
    assert_eq!(three - one, 2 * STEPS_PER_NULL, "{one} {three}");
}

/// What one declaration `await using x = null;` costs as far as the first await of its scope:
/// the instructions that evaluate it (`Null`), add it (`AddDisposable`), initialize its binding
/// (`SetLocal`) and drop the value (`Pop`), and the step of its round in the core.
const STEPS_PER_NULL: u64 = 5;

/// The passes of the credit test: 400; 16 in the collect mode, where every safe point collects
/// the whole heap.
const PASSES: u32 = if cfg!(feature = "collect-every-safe-point") {
    16
} else {
    400
};

/// What the progress and the box of one pass may cost above the realm and the script: one pass
/// fits in it, the scopes of all the passes uncredited do not.
const SCOPE_ROOM: u64 = 16 * 1_024;

/// What the script of the credit test needs above the realm: its text, its functions and names,
/// and the activation of its async function.
const SCRIPT_ROOM: u64 = 160 * 1_024;

/// The bytes an agent with the test limits holds after `create_realm` and a collection.
fn realm_bytes() -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let _realm = realm(&mut agent);
    agent.collect().unwrap();
    agent.heap_bytes().unwrap()
}

/// The charge of the scope and of its progress: a loop of [`PASSES`] passes in one async
/// function, each a block with an `await using` binding whose method answers a promise, left in
/// turn by the end of the block, by `continue`, by `break` out of an inner loop and by a throw
/// caught in the pass; the host function `gcNow` collects at each pass, so the promises and
/// closures of the awaits do not pile up. `memory_bytes` leaves [`SCOPE_ROOM`] above the realm and the script: one
/// pass fits, [`PASSES`] uncredited boxes (the box holds the progress, charged when the scope is
/// pushed, `interp/using.rs`) do not, so the jobs end in a normal checkpoint and not in
/// `MemoryBudget`.
#[test]
fn a_loop_of_await_using_scopes_credits_the_progress_at_every_exit() {
    let realm_bytes = realm_bytes();
    let mut limits = limits();
    limits.memory_bytes = realm_bytes + SCRIPT_ROOM + SCOPE_ROOM;
    limits.steps_per_entry = 1 << 30;
    let (mut agent, realm) = world_with(limits);
    let source = format!(
        "var o = {{ async [Symbol.asyncDispose]() {{}} }}, k = 0, done = false; \
         async function loop() {{ \
             for (var i = 0; i < {PASSES}; i++) {{ \
                 gcNow(); var w = i % 4; \
                 if (w === 0) {{ await using r = o; k++; }} \
                 else if (w === 1) {{ await using r = o; continue; }} \
                 else if (w === 2) {{ for (;;) {{ await using r = o; break; }} k++; }} \
                 else {{ try {{ await using r = o; throw 0; }} catch (e) {{ k++; }} }} \
             }} \
             done = true; \
         }} \
         loop(); 0;"
    );
    run(&mut agent, &realm, &source);
    normal(&mut agent);
    let expected = (PASSES - PASSES / 4).to_string();
    assert_eq!(
        text(&mut agent, &realm, "done + ' ' + k"),
        format!("true {expected}")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The passes of the heap test: 200; 1 in the collect mode, where every safe point collects.
const HEAP_PASSES: u32 = if cfg!(feature = "collect-every-safe-point") {
    1
} else {
    200
};

/// `live_bytes()` after the jobs of `call` ran and two collections, and before it: the box, the
/// progress and the list of every scope are credited on every way out, so the two are equal. The
/// script is parsed and run once before the first reading. `heap_bytes()` is not compared: the
/// second run of `viaGenReturn` grew an arena the first had not (by 229,376 bytes) at 400 host
/// functions of `task test-realm-sizes`, and the arenas keep their capacity; a charge left
/// behind is in the live reading.
fn live_before_and_after(agent: &mut Agent<TestHost>, realm: &Realm, call: &str) -> (u64, u64) {
    let script = parse(agent, realm, call);
    drop(agent.evaluate_script(&script).unwrap());
    normal(agent);
    agent.collect().unwrap();
    agent.collect().unwrap();
    let before = agent.live_bytes().unwrap();
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(matches!(outcome, HostOutcome::Normal(_)), "{call}");
    drop(outcome);
    normal(agent);
    agent.collect().unwrap();
    agent.collect().unwrap();
    (before, agent.live_bytes().unwrap())
}

/// The heap returns after every way out of an `await using` scope: the end, `break`, `continue`,
/// `return`, a throw caught outside, a throw of the method, a generator returned, thrown into or
/// left suspended, a `for`-`of` head, a `null` resource and a sync `@@dispose` one: the live
/// bytes return after each, and the runs of two of them in a new agent reuse their slots
/// (`support::host::assert_the_runs_reuse_their_slots`).
#[test]
fn the_heap_returns_after_every_way_out_of_an_await_using_scope() {
    let (mut agent, realm) = world();
    let setup = "var o = { async [Symbol.asyncDispose]() {} }, s = { [Symbol.dispose]() {} }; \
         var bad = { async [Symbol.asyncDispose]() { throw 1; } }; \
         function ok() {} \
         async function normalEnd(n) { for (var i = 0; i < n; i++) { { await using a = o; } } } \
         async function viaBreak(n) { for (var i = 0; i < n; i++) { for (;;) { await using a = o; break; } } } \
         async function viaContinue(n) { for (var i = 0; i < n; i++) { await using a = o; continue; } } \
         async function viaReturn(n) { async function f() { await using a = o; return 1; } for (var i = 0; i < n; i++) await f(); } \
         async function viaThrow(n) { for (var i = 0; i < n; i++) { try { await using a = o; throw 0; } catch (e) {} } } \
         async function viaMethodThrows(n) { for (var i = 0; i < n; i++) { try { await using a = bad; await using b = o; throw 2; } catch (e) {} } } \
         async function viaNull(n) { for (var i = 0; i < n; i++) { await using a = null, b = undefined; } } \
         async function viaSync(n) { for (var i = 0; i < n; i++) { await using a = s; using b = s; } } \
         async function viaForOf(n) { for (var i = 0; i < n; i++) { for (await using a of [o, o]) { break; } } } \
         async function viaForHead(n) { for (var i = 0; i < n; i++) { for (await using a = o, b = o; false; ) {} } } \
         async function viaGenReturn(n) { async function* g() { await using a = o; yield 1; } \
             for (var i = 0; i < n; i++) { var it = g(); await it.next(); await it.return(0); } } \
         async function viaGenThrow(n) { async function* g() { await using a = o; yield 1; } \
             for (var i = 0; i < n; i++) { var it = g(); await it.next(); try { await it.throw(0); } catch (e) {} } } \
         async function viaGenDropped(n) { async function* g() { await using a = o; yield 1; } \
             for (var i = 0; i < n; i++) { var it = g(); await it.next(); } } \
         0;";
    run(&mut agent, &realm, setup);
    let mut wrong = Vec::new();
    for name in [
        "normalEnd",
        "viaBreak",
        "viaContinue",
        "viaReturn",
        "viaThrow",
        "viaMethodThrows",
        "viaNull",
        "viaSync",
        "viaForOf",
        "viaForHead",
        "viaGenReturn",
        "viaGenThrow",
        "viaGenDropped",
    ] {
        let (before, after) =
            live_before_and_after(&mut agent, &realm, &format!("{name}({HEAP_PASSES});"));
        if before != after {
            wrong.push(format!("{name}: {before} -> {after}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    // The runs reuse the slots the runs before them freed: six runs of two of the ways, a
    // collection after each, read the same `heap_bytes()` after the third and the sixth. A heap
    // that frees a slot and never hands it out again grows an arena every few runs, which the
    // live readings above leave out. A new agent runs them: the arenas the ways above grew have
    // room for six runs of slots never used.
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        "var o = { async [Symbol.asyncDispose]() {} }; \
         async function viaForHead(n) { for (var i = 0; i < n; i++) { for (await using a = o, b = o; false; ) {} } } \
         async function viaBreak(n) { for (var i = 0; i < n; i++) { for (;;) { await using a = o; break; } } } \
         0;",
    );
    for name in ["viaForHead", "viaBreak"] {
        let script = parse(&mut agent, &realm, &format!("{name}({REUSE_PASSES});"));
        support::host::assert_the_runs_reuse_their_slots(&mut agent, name, |agent| {
            drop(agent.evaluate_script(&script).unwrap());
            normal(agent);
        });
    }
}

/// The passes of each run of the reuse check: 200; 40 in the collect mode, where the one pass of
/// [`HEAP_PASSES`] makes too few records for six runs to pass the room of an arena.
const REUSE_PASSES: u32 = if cfg!(feature = "collect-every-safe-point") {
    40
} else {
    200
};

/// The helpers of the scenario tests below: `L` writes to the log, `ticks(n)` is a chain of `n`
/// promise jobs that logs `t1` to `t<n>`, `run(f, n)` calls the async function `f` and logs how
/// its promise settled (`ok:` or `rej:` and the value) among the ticks, and the resources log
/// their disposal: `ar` through an async method, `sr` through a sync one, `tr` through one that
/// throws. The log is joined into `result` after the last tick.
const SCENARIO_PRELUDE: &str = r#"
var log = [], result = 'NORESULT';
function L(x) { log.push(String(x)); }
function show(e) {
  if (e instanceof SuppressedError) return 'SE(' + show(e.error) + ',' + show(e.suppressed) + ')';
  if (e && typeof e === 'object' && 'tag' in e) return e.tag;
  if (e instanceof Error) return e.constructor.name;
  return String(e);
}
function ticks(n) {
  var p = Promise.resolve();
  for (var i = 1; i <= n; i++) (function (i) { p = p.then(function () { L('t' + i); }); })(i);
  return p;
}
function run(f, n) {
  var p = f();
  p.then(function (v) { L('ok:' + show(v)); }, function (e) { L('rej:' + show(e)); });
  ticks(n || 10).then(function () { result = log.join(); });
}
function ar(n) { return { async [Symbol.asyncDispose]() { L(n); } }; }
function sr(n) { return { [Symbol.dispose]() { L(n); } }; }
function tr(n, tag) { return { [Symbol.asyncDispose]() { L(n); throw { tag: tag }; } }; }
"#;

/// The log `result` holds after `body` ran in a fresh realm after [`SCENARIO_PRELUDE`] and every
/// job it started ended: the order of the calls and the tick each one happened at.
fn scenario(body: &str) -> String {
    let (mut agent, realm) = world();
    run(
        &mut agent,
        &realm,
        &format!("{SCENARIO_PRELUDE}\n{body}\n0;"),
    );
    normal(&mut agent);
    assert_eq!(agent.state(), AgentState::Alive);
    text(&mut agent, &realm, "result")
}

/// `await using` directly in a catch body and directly in a finally body is a scope of its own
/// (`ResourcesOpen` of the body, `swell_compiler`, `statement.rs`) whose exit awaits the
/// disposal, in the order and with the ticks of another engine's answers (recorded from it). In
/// the third case the try block's own scope is disposed first, and the throw of the finally
/// body's disposal rejects the function.
#[test]
fn await_using_directly_in_a_catch_body_and_a_finally_body_awaits_the_disposal() {
    let cases = [
        (
            "async function f() { try { throw { tag: 'P' }; } catch (e) { await using a = ar('a'); L('incatch'); return 'c'; } } run(f);",
            "incatch,a,t1,ok:c,t2,t3,t4,t5,t6,t7,t8,t9,t10",
        ),
        (
            "async function f() { try { return 'v'; } finally { await using a = ar('a'); L('infin'); } } run(f);",
            "infin,a,t1,ok:v,t2,t3,t4,t5,t6,t7,t8,t9,t10",
        ),
        (
            "async function f() { try { await using a = ar('a'); } finally { await using b = tr('b', 'B'); L('infin'); } } run(f);",
            "a,infin,b,t1,rej:B,t2,t3,t4,t5,t6,t7,t8,t9,t10",
        ),
    ];
    for (body, expected) in cases {
        assert_eq!(scenario(body), expected, "{body}");
    }
}

/// The async iterator the head scenarios iterate: `n` passes whose value is `item`, an
/// expression of the pass's counter `i`; a `return` that awaits, so that the order of the
/// iterator's close and the disposal of the pass shows in the ticks.
fn async_iterator(item: &str) -> String {
    format!(
        "function aiter(n) {{ var i = 0; return {{ [Symbol.asyncIterator]() {{ return this; }}, \
         async next() {{ L('next' + i); return i < n ? {{ value: {item}, done: false }} : \
         {{ done: true, value: undefined }}; }}, \
         async return() {{ L('ret-start'); await null; L('ret-end'); return {{}}; }} }}; }}"
    )
}

/// `for await (await using x of …)` and `for await (using x of …)` dispose the binding of each
/// pass on every way out of the pass (the end, `break`, `return`, a throw), in the order and with
/// the ticks of another engine (recorded from it): the head's scope is entered for each pass and
/// closed before the iterator is.
#[test]
fn the_heads_of_for_await_dispose_each_pass_in_order_with_the_close_of_the_iterator() {
    let ar_items = async_iterator("ar('x' + i++)");
    let sr_items = async_iterator("sr('x' + i++)");
    let throwing = async_iterator("{ [Symbol.dispose]() { L('d' + i); throw { tag: 'D' }; } }");
    let cases = [
        (
            format!("{ar_items} async function f() {{ for await (await using x of aiter(3)) {{ L('pass'); break; }} L('end'); }} run(f, 18);"),
            "next0,pass,x0,t1,ret-start,t2,ret-end,t3,end,t4,ok:undefined,t5,t6,t7,t8,t9,t10,t11,t12,t13,t14,t15,t16,t17,t18",
        ),
        (
            format!("{ar_items} async function f() {{ for await (await using x of aiter(2)) {{ L('pass'); }} L('end'); }} run(f, 18);"),
            "next0,pass,x0,t1,next1,t2,pass,x1,t3,next2,t4,end,t5,ok:undefined,t6,t7,t8,t9,t10,t11,t12,t13,t14,t15,t16,t17,t18",
        ),
        (
            format!("{ar_items} async function f() {{ for await (await using x of aiter(3)) {{ L('pass'); return 'R'; }} L('end'); }} run(f, 18);"),
            "next0,pass,x0,t1,ret-start,t2,ret-end,t3,t4,ok:R,t5,t6,t7,t8,t9,t10,t11,t12,t13,t14,t15,t16,t17,t18",
        ),
        (
            format!("{ar_items} async function f() {{ for await (await using x of aiter(3)) {{ L('pass'); throw {{ tag: 'B' }}; }} L('end'); }} run(f, 18);"),
            "next0,pass,x0,t1,ret-start,t2,ret-end,t3,t4,rej:B,t5,t6,t7,t8,t9,t10,t11,t12,t13,t14,t15,t16,t17,t18",
        ),
        (
            "async function f() { for await (await using x of [ar('p'), ar('q')]) { L('pass'); } L('end'); } run(f, 18);".to_string(),
            "t1,pass,p,t2,t3,t4,pass,q,t5,t6,t7,end,t8,ok:undefined,t9,t10,t11,t12,t13,t14,t15,t16,t17,t18",
        ),
        (
            format!("{sr_items} async function f() {{ for await (using x of aiter(3)) {{ L('pass'); break; }} L('end'); }} run(f, 18);"),
            "next0,pass,x0,ret-start,t1,ret-end,t2,end,t3,ok:undefined,t4,t5,t6,t7,t8,t9,t10,t11,t12,t13,t14,t15,t16,t17,t18",
        ),
        (
            format!("{sr_items} async function f() {{ for await (using x of aiter(2)) {{ L('pass'); }} L('end'); }} run(f, 18);"),
            "next0,pass,x0,next1,t1,pass,x1,next2,t2,end,t3,ok:undefined,t4,t5,t6,t7,t8,t9,t10,t11,t12,t13,t14,t15,t16,t17,t18",
        ),
        (
            format!("{throwing} async function f() {{ for await (using x of aiter(3)) {{ L('pass'); throw {{ tag: 'B' }}; }} L('end'); }} run(f, 18);"),
            "next0,pass,d0,ret-start,t1,ret-end,t2,t3,rej:SE(D,B),t4,t5,t6,t7,t8,t9,t10,t11,t12,t13,t14,t15,t16,t17,t18",
        ),
    ];
    for (body, expected) in cases {
        assert_eq!(scenario(&body), expected, "{body}");
    }
}

/// Assignment to an `await using` binding throws a TypeError, and the scope still disposes the
/// resource before the catch outside it runs: the bindings of `using` and `await using`
/// declarations are immutable like those of `const` (IsConstantDeclaration,
/// `#sec-static-semantics-isconstantdeclaration`; the draft's BlockDeclarationInstantiation creates
/// them as immutable bindings). The other engine does not throw here; swell follows the draft.
/// The `using` form of the same rule is held in `using_scope_exits.rs` ("not assignable").
#[test]
fn assignment_to_an_await_using_binding_throws_and_the_scope_still_disposes() {
    let body = "async function f() { try { await using r = ar('a'); r = 1; L('not-reached'); } \
         catch (e) { L(e.constructor.name); } } run(f);";
    assert_eq!(
        scenario(body),
        "a,TypeError,t1,ok:undefined,t2,t3,t4,t5,t6,t7,t8,t9,t10"
    );
}

/// The two other places where swell follows the draft and the other engine does not are held in
/// the parser's tests: `for (await using x = …;;)` parses (`using_places.rs`, "Attack 1", the
/// case `async function f(){ for (await using x = null;;) break; }`; the `for` statement's
/// LexicalDeclaration includes AwaitUsingDeclaration, `#sec-for-statement`), and `await using`
/// directly in a case clause is a SyntaxError (`using_places.rs`, the cases whose answer reads
/// "an await using declaration is not allowed directly in a case or default clause"; the
/// early errors of `#sec-switch-statement-static-semantics-early-errors`). The runtime of the
/// first is held here: a `for` head's scope disposes after the loop ends, in reverse order, one
/// await for each resource (DisposeResources step c.ii.2; the job after `b`'s await is queued
/// before `t1`, the job after `a`'s await after it, so `a` runs before `t1` and `end` after it).
#[test]
fn a_for_head_with_await_using_disposes_after_the_loop_in_reverse_order() {
    let body = "async function f() { for (await using a = ar('a'), b = ar('b'); L('test'), false; ) { } \
         L('end'); } run(f);";
    assert_eq!(
        scenario(body),
        "test,b,a,t1,end,t2,ok:undefined,t3,t4,t5,t6,t7,t8,t9,t10"
    );
}

/// Three resources, the one disposed first throws, the second answers a promise: `mask` has a bit
/// for each method that ran, `caught` and `fin` are set by the catch and the finally of the
/// function.
const SWEEP_SETUP: &str = "var mask = 0, caught = 0, fin = 0; \
    async function f() { try { \
        await using a = { async [Symbol.asyncDispose]() { for (var i = 0; i < 40; i++) {} mask |= 1; } }; \
        await using b = { [Symbol.asyncDispose]() { for (var j = 0; j < 5; j++) {} mask |= 2; return Promise.resolve(); } }; \
        await using c = { async [Symbol.asyncDispose]() { mask |= 4; throw 7; } }; \
    } catch (e) { caught = 1; } finally { fin = 1; } } 0;";

/// How an outcome ended, as one word.
fn kind_of<T>(outcome: &HostOutcome<T>) -> String {
    match outcome {
        HostOutcome::Normal(_) => "normal".to_string(),
        HostOutcome::Throw(_) => "throw".to_string(),
        HostOutcome::Terminated(termination) => format!("{termination:?}"),
    }
}

/// What one run of [`SWEEP_SETUP`] and a call of `f` left at a step budget: how each of the three
/// entries ended (setup, call, checkpoint), the steps each took, whether the agent is alive, and
/// the flags `mask,caught,fin` read after the call and after three more checkpoints.
#[derive(Debug)]
struct SweepRun {
    kinds: Vec<String>,
    steps: Vec<u64>,
    alive: bool,
    flags: Vec<String>,
}

/// The run of [`SWEEP_SETUP`] and a call of `f`, each entry with `budget` steps.
fn sweep_run(budget: u64) -> SweepRun {
    let mut small = limits();
    small.steps_per_entry = budget;
    let (mut agent, realm) = world_with(small);
    let mut run = SweepRun {
        kinds: Vec::new(),
        steps: Vec::new(),
        alive: true,
        flags: Vec::new(),
    };
    let setup = eval(&mut agent, &realm, SWEEP_SETUP);
    run.kinds.push(kind_of(&setup));
    run.steps.push(agent.last_entry_steps().unwrap_or(0));
    drop(setup);
    if run.kinds[0] != "normal" {
        run.alive = agent.state() == AgentState::Alive;
        return run;
    }
    let called = eval(&mut agent, &realm, "f(); 0;");
    run.kinds.push(kind_of(&called));
    run.steps.push(agent.last_entry_steps().unwrap_or(0));
    drop(called);
    if agent.state() == AgentState::Alive {
        let checkpoint = agent.perform_microtask_checkpoint().unwrap();
        run.kinds.push(kind_of(&checkpoint));
        run.steps.push(agent.last_entry_steps().unwrap_or(0));
    }
    let flags = |agent: &mut Agent<TestHost>, realm: &Realm| {
        text(agent, realm, "mask + ',' + caught + ',' + fin")
    };
    if agent.state() == AgentState::Alive {
        let first = flags(&mut agent, &realm);
        run.flags.push(first);
        for _ in 0..3 {
            if agent.state() == AgentState::Alive {
                drop(agent.perform_microtask_checkpoint());
            }
        }
        if agent.state() == AgentState::Alive {
            let later = flags(&mut agent, &realm);
            run.flags.push(later);
        }
    }
    run.alive = agent.state() == AgentState::Alive;
    run
}

/// Whether `flags` (`mask,caught,fin`) is a state the disposal may leave: the methods ran in the
/// order c, b, a (a mask of 0, 4, 6 or 7, never a method after the one a termination ended), and
/// the catch and the finally of the function ran only after all three (a mask of 7).
fn sweep_flags_ok(flags: &str) -> bool {
    let parts: Vec<&str> = flags.split(',').collect();
    let &[mask, caught, fin] = parts.as_slice() else {
        return false;
    };
    match mask {
        "7" => true,
        "0" | "4" | "6" => caught == "0" && fin == "0",
        _ => false,
    }
}

/// Every how-many-th step budget the sweep tries: one in 12 of the counts from the setup's steps
/// to the end of the checkpoint (585 of them, 8.5 CPU seconds; 49 runs in the gate), one in 40
/// with a collection at every safe point. A stride keeps the test inside its CPU bound; the
/// terminated runs it meets lie across the call and the checkpoint.
const SWEEP_STRIDE: u64 = if cfg!(feature = "collect-every-safe-point") {
    40
} else {
    12
};

/// A termination by the step budget at a sample of the counts of one disposal: a termination
/// ends the run at once with the agent alive, no method runs after it (the mask is a prefix of the
/// order c, b, a), and no catch or finally of the function runs before the disposal completes. The
/// budget is spent in the setup (its entry), in the call that starts the disposal (its entry) or in
/// the job that continues it (the checkpoint's entry).
#[test]
fn an_await_using_disposal_ended_by_the_step_budget_at_a_sample_of_the_counts_is_safe() {
    let full = sweep_run(u64::MAX);
    assert_eq!(full.flags, ["7,1,1", "7,1,1"], "{full:?}");
    let (setup, call, checkpoint) = (full.steps[0], full.steps[1], full.steps[2]);
    let mut bad = Vec::new();
    let mut ended = 0;
    let mut budget = setup.max(40);
    while budget <= call.max(checkpoint) + 1 {
        let run = sweep_run(budget);
        if run.kinds.iter().any(|kind| kind == "StepBudget") {
            ended += 1;
        }
        let kinds_ok = run
            .kinds
            .iter()
            .all(|kind| kind == "normal" || kind == "StepBudget");
        if !run.alive || !kinds_ok || !run.flags.iter().all(|flags| sweep_flags_ok(flags)) {
            bad.push(format!("budget {budget}: {run:?}"));
        }
        budget += SWEEP_STRIDE;
    }
    assert!(
        bad.is_empty(),
        "{} bad, first: {:?}",
        bad.len(),
        bad.first()
    );
    assert!(ended > 3, "{ended} runs ended by the budget");
}
