//! `DisposableStack` (`#sec-disposablestack-objects`), written by `story:disposable-stack`:
//! HOST-281 by its name, the charge of a stack's resource list to the step and memory budgets,
//! and the values a stack holds across a collection and across every call into script. The
//! behaviour of each clause is held by the test262 part of the story. Run also with the feature
//! `collect-every-safe-point`, where the loops take smaller counts: a collection at every safe
//! point walks the whole realm after each instruction.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval, eval_text};
use swell::{
    Agent, AgentState, Completion, Cx, HostCall, Limits, Outcome as HostOutcome, Realm,
    Termination, Value,
};

/// Resources the walk of the memory test adds: 5,000; 400 with the feature
/// `collect-every-safe-point`.
const RESOURCES: u64 = if cfg!(feature = "collect-every-safe-point") {
    400
} else {
    5_000
};

/// Resources the control disposes: 5,000; 20 with the feature (the list still grows once, from
/// 16 to 32).
const CONTROL: u64 = if cfg!(feature = "collect-every-safe-point") {
    20
} else {
    5_000
};

/// The steps per entry of the step test: the loop of `defer` calls spends them: 5,000; 300 with
/// the feature.
const STEP_LIMIT: u64 = if cfg!(feature = "collect-every-safe-point") {
    300
} else {
    5_000
};

/// The bytes above the realm's reading the memory budget of the memory test allows: 256 KiB (the
/// array of 5,000 functions takes a third of it, the list of 5,000 resources needs more than
/// the rest); 24 KiB with the feature (the array of 400 takes a quarter, the list of 400 needs
/// more than the rest).
const BUDGET_ROOM: u64 = if cfg!(feature = "collect-every-safe-point") {
    24 * 1024
} else {
    256 * 1024
};

/// The steps per entry of the test of HOST-281: the loop that never ends spends them: 5,000;
/// 1,000 with the feature.
const STEPS: u64 = if cfg!(feature = "collect-every-safe-point") {
    1_000
} else {
    5_000
};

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

/// HOST-281: a termination inside `DisposableStack.prototype.dispose`, or inside a dispose
/// method that it calls, ends the call with that termination and runs no further dispose method
/// and no other script. Three functions are deferred; the last registered runs first and loops
/// forever; the entry ends in `StepBudget`, a second entry finds that neither of the other two
/// ran, and `state()` reads what any other termination leaves.
#[test]
fn host_281_a_termination_in_a_stack_dispose_runs_no_further_method() {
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

    let probe = {
        let (agent, _realm) = world(limits());
        bytes(&agent)
    };
    let (mut agent, realm) = world(Limits {
        memory_bytes: probe + BUDGET_ROOM,
        ..limits()
    });
    run(
        &mut agent,
        &realm,
        &format!(
            "var f = function () {{}}, s = new DisposableStack(), \
             fns = new Array({RESOURCES}).fill(f); 0"
        ),
    );
    run(&mut agent, &realm, "fns.forEach(Boolean); 0");
    match eval(&mut agent, &realm, "fns.forEach(s.defer, s); 0") {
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
#[test]
fn a_stack_disposes_in_reverse_order_and_gives_its_room_back() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        &format!(
            "var seen = 0, bad = 0, expect = {last}, s = new DisposableStack(), t, n = 0, \
             check = function (i) {{ if (i !== expect) bad++; expect--; seen++; }}; 0",
            last = CONTROL - 1
        ),
    );
    collect(&mut agent);
    let base = bytes(&agent);
    run(
        &mut agent,
        &realm,
        &format!("for (; n < {CONTROL}; n++) s.adopt(n, check); 0"),
    );
    says(
        &mut agent,
        &realm,
        "[seen, s.disposed].join()",
        "\"0,false\"",
    );
    collect(&mut agent);
    let filled = bytes(&agent);
    assert!(filled > base, "the list is charged: {filled} after {base}");
    says(&mut agent, &realm, "s.dispose()", "undefined");
    says(
        &mut agent,
        &realm,
        "[seen, bad, s.disposed].join()",
        &format!("\"{CONTROL},0,true\""),
    );
    collect(&mut agent);
    assert_eq!(bytes(&agent), base, "disposing gives the room back");

    // An undisposed stack that nothing reaches is freed with its list, and no method runs.
    run(
        &mut agent,
        &realm,
        &format!(
            "t = new DisposableStack(); \
             for (n = 0; n < {CONTROL}; n++) t.adopt(n, check); t = undefined; 0"
        ),
    );
    collect(&mut agent);
    collect(&mut agent);
    assert_eq!(bytes(&agent), base, "collecting gives the room back");
    says(&mut agent, &realm, &format!("seen === {CONTROL}"), "true");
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
