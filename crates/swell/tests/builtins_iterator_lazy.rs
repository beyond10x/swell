//! The lazy Iterator helpers of slice 15 (`story:iterator-lazy-helpers`): `Iterator.prototype.map`,
//! `filter`, `take`, `drop` and `flatMap` (`#sec-iteratorprototype.map` and the clauses beside
//! it) as native state machines, and the places the walk of `builtins_symbol_values` reaches.
//! The behaviour the clauses state is held by test262 (`built-ins/Iterator/prototype`); the
//! tests here hold what test262 does not: HOST-280, a charge, and the state of a helper across a
//! collection. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::cell::RefCell;

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval, eval_text};
use swell::{
    AgentState, Completion, Cx, HostCall, InterruptHandle, Outcome as HostOutcome, Termination,
    Value,
};

/// The `steps_per_entry` of the termination tests and of the charge test: 10,000; 1,000 with the
/// feature `collect-every-safe-point`, where every safe point collects the whole heap.
const STEP_LIMIT: u64 = if cfg!(feature = "collect-every-safe-point") {
    1_000
} else {
    10_000
};

/// The values `drop` skips in the charge test: 100 and 200; 10 and 20 with the feature.
const SKIPS: u64 = if cfg!(feature = "collect-every-safe-point") {
    10
} else {
    100
};

/// The room above its realm the memory test leaves: 160,000 bytes.
const MEMORY_ROOM: u64 = 160_000;

thread_local! {
    /// The handle the host function of the interrupt variant sets.
    static HANDLE: RefCell<Option<InterruptHandle>> = const { RefCell::new(None) };
}

/// A host function that sets the interrupt flag and answers `undefined`.
fn interrupt_now(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    HANDLE.with(|slot| {
        if let Some(handle) = slot.borrow().as_ref() {
            handle.interrupt();
        }
    });
    Ok(Value::Undefined)
}

/// A host function that asks for a collection at the next safe point and answers `undefined`.
fn collect_now(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

/// The script that makes a `map` helper `h` over `it`, an iterator whose `return` counts its
/// calls in `calls`, with a mapper whose body is `body`.
fn mapped_over_counted_iterator(body: &str) -> String {
    format!(
        "var calls = 0;\n\
         var it = {{ next: function () {{ return {{ value: 1, done: false }}; }},\n\
                    return: function () {{ calls++; return {{}}; }} }};\n\
         var h = Iterator.prototype.map.call(it, function (v) {{ {body} }});\n\
         \"ready\";"
    )
}

/// What a termination inside the helper leaves, read from the agent that ended in it: no
/// `return` of the underlying iterator ran (`calls` is 0, before and after a second `next`),
/// the helper is completed (its `next` answers done), and the agent is alive.
fn assert_nothing_ran(
    agent: &mut swell::Agent<TestHost>,
    realm: &swell::Realm,
    label: &str,
    handle: Option<&InterruptHandle>,
) {
    if let Some(handle) = handle {
        handle.clear();
    }
    agent.collect().unwrap();
    assert_eq!(agent.state(), AgentState::Alive, "{label}");
    assert_eq!(eval_text(agent, realm, "calls;"), normal("0"), "{label}");
    assert_eq!(
        eval_text(agent, realm, "h.next().done;"),
        normal("true"),
        "{label}: the helper is completed"
    );
    assert_eq!(
        eval_text(agent, realm, "calls;"),
        normal("0"),
        "{label}: and its next closed nothing"
    );
}

/// The bytes an agent with the test limits holds after `create_realm` and a collection.
fn realm_bytes() -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let _realm = realm(&mut agent);
    agent.collect().unwrap();
    agent.heap_bytes().unwrap()
}

/// HOST-280: a termination that ends a call to a helper's `next`, or the callback the helper
/// made, runs no `return` method of any underlying iterator and no other script. A `map` helper
/// over an iterator whose `return` bumps the global `calls` has a mapper that loops forever (the
/// step budget ends the run), that grows a String until the memory budget refuses it, or that
/// calls a host function that sets the interrupt flag. Each run ends in the termination; then
/// `calls` reads 0, a second `next` answers done and `calls` still reads 0, and the agent is
/// alive. Each variant is an agent of its own.
#[test]
fn host_280_a_termination_in_a_helpers_next_runs_no_return() {
    // The step budget.
    let mut few = limits();
    few.steps_per_entry = STEP_LIMIT;
    let mut agent = agent_with(few).unwrap();
    let realm_ref = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm_ref,
            &mapped_over_counted_iterator("for (;;) {}")
        ),
        normal("\"ready\"")
    );
    assert_eq!(
        eval_text(&mut agent, &realm_ref, "h.next();"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_nothing_ran(&mut agent, &realm_ref, "step budget", None);

    // The memory budget.
    let mut tight = limits();
    tight.memory_bytes = realm_bytes() + MEMORY_ROOM;
    let mut agent = agent_with(tight).unwrap();
    let realm_ref = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm_ref,
            &mapped_over_counted_iterator("var s = \"xxxxxxxx\"; for (;;) { s += s; }")
        ),
        normal("\"ready\"")
    );
    assert_eq!(
        eval_text(&mut agent, &realm_ref, "h.next();"),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    assert_nothing_ran(&mut agent, &realm_ref, "memory budget", None);

    // The interrupt, set by a host function the mapper calls.
    let mut agent = agent_with(limits()).unwrap();
    let realm_ref = realm(&mut agent);
    define_function(&mut agent, &realm_ref, "stop", 0, interrupt_now, false);
    let handle = agent.interrupt_handle();
    HANDLE.with(|slot| slot.replace(Some(handle.clone())));
    assert_eq!(
        eval_text(
            &mut agent,
            &realm_ref,
            &mapped_over_counted_iterator("stop(); return v;")
        ),
        normal("\"ready\"")
    );
    assert_eq!(
        eval_text(&mut agent, &realm_ref, "h.next();"),
        Outcome::Terminated(Termination::Interrupted)
    );
    HANDLE.with(|slot| slot.replace(None));
    assert_nothing_ran(&mut agent, &realm_ref, "interrupt", Some(&handle));
}

/// The steps one entry of `body` took after `setup`, which both end normally.
fn steps_of(setup: &str, body: &str) -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let realm_ref = realm(&mut agent);
    assert!(matches!(
        eval(&mut agent, &realm_ref, setup),
        HostOutcome::Normal(_)
    ));
    let outcome = eval(&mut agent, &realm_ref, body);
    assert!(matches!(outcome, HostOutcome::Normal(_)), "{body}");
    agent.last_entry_steps().unwrap()
}

/// The endless iterator of the charge test: `next` answers one shared result.
const ENDLESS: &str = "var result = { value: 1, done: false };\n\
     var it = { next: function () { return result; } };\n\
     var limit = Number.MAX_SAFE_INTEGER;\n";

/// `drop` and `take` charge a step for each value they read (`#sec-iteratorprototype.drop`,
/// step "Repeat, while remaining > +0𝔽"; `.take`, "Repeat"): `drop(1e9)` over an endless
/// iterator ends in `Terminated(StepBudget)` with `last_entry_steps()` at the budget, and so do
/// `take(1e9)` read by a loop of `next` calls. The cost of one skipped value is the same for
/// every count: `drop(2 * SKIPS)` costs `SKIPS` rounds more than `drop(SKIPS)`, and a round is
/// exactly 4 steps: the 3 of the call of the iterator's `next` and the 1 the round charges
/// before it calls, so a round that did not charge would cost 3 (read on the mutant that removes
/// the charge).
#[test]
fn take_and_drop_charge_a_step_per_skipped_value() {
    let mut few = limits();
    few.steps_per_entry = STEP_LIMIT;
    let mut agent = agent_with(few).unwrap();
    let realm_ref = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm_ref,
            &format!("{ENDLESS}Iterator.prototype.drop.call(it, 1e9).next();")
        ),
        Outcome::Terminated(Termination::StepBudget),
        "drop"
    );
    assert_eq!(agent.last_entry_steps(), Ok(STEP_LIMIT));
    assert_eq!(agent.state(), AgentState::Alive);

    let mut agent = agent_with(few).unwrap();
    let realm_ref = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm_ref,
            &format!(
                "{ENDLESS}var t = Iterator.prototype.take.call(it, 1e9);\n\
                 for (;;) t.next();"
            )
        ),
        Outcome::Terminated(Termination::StepBudget),
        "take"
    );
    assert_eq!(agent.last_entry_steps(), Ok(STEP_LIMIT));

    let few_skips = steps_of(
        ENDLESS,
        &format!("Iterator.prototype.drop.call(it, {SKIPS}).next();"),
    );
    let many_skips = steps_of(
        ENDLESS,
        &format!("Iterator.prototype.drop.call(it, {}).next();", 2 * SKIPS),
    );
    let per_round = (many_skips - few_skips) / SKIPS;
    assert_eq!(
        (many_skips - few_skips) % SKIPS,
        0,
        "a round costs a fixed amount"
    );
    assert_eq!(
        per_round,
        DROP_ROUND_STEPS,
        "{few_skips} steps for {SKIPS} skips, {many_skips} for {}",
        2 * SKIPS
    );
}

/// The steps of one round of `drop` over the iterator of [`ENDLESS`]: the call of its `next`
/// and the step the round charges before it.
const DROP_ROUND_STEPS: u64 = 4;

/// A `map` helper whose mapper asks for a collection between two reads of a value only the
/// helper's state holds. The iterator `it` is made inside a function and not named by the script
/// after it: only the helper holds it, with its `next` and the closure's counter. The mapper
/// calls `gc()` (a collection at the next safe point), then answers its value doubled; the
/// helper answers 2, 4 and 6 for the three values and then done, so the state, the counter that
/// the mapper reads as its second argument and the iterator survived the collections. The
/// callback form of the lib test of `helper.rs`.
#[test]
fn a_collection_inside_a_map_callback_keeps_the_helper_state() {
    let mut agent = agent_with(limits()).unwrap();
    let realm_ref = realm(&mut agent);
    define_function(&mut agent, &realm_ref, "gc", 0, collect_now, false);
    let source = "var h = (function () {\n\
           var n = 0;\n\
           var it = { next: function () { n++; return n > 3 ? { done: true } : { value: n, done: false }; } };\n\
           return Iterator.prototype.map.call(it, function (v, i) { gc(); gc(); return v * 2 + i * 100; });\n\
         })();\n\
         var out = [];\n\
         for (var k = 0; k < 4; k++) { var r = h.next(); out.push(r.done ? \"done\" : r.value); }\n\
         out.join();";
    assert_eq!(
        eval_text(&mut agent, &realm_ref, source),
        normal("\"2,104,206,done\"")
    );
}

/// A `flatMap` helper suspended inside an inner iterator, with every other reference of the
/// script dropped: a collection, then `next()` continues the same inner iterator (the second
/// value is 12, from the inner's own counter) and `return()` closes the inner iterator and then
/// the outer one, each once, in that order, read through the log of their `return` methods.
#[test]
fn a_helper_keeps_its_iterators_across_collect() {
    let mut agent = agent_with(limits()).unwrap();
    let realm_ref = realm(&mut agent);
    define_function(&mut agent, &realm_ref, "gc", 0, collect_now, false);
    let source = "var log = [];\n\
         var h = (function () {\n\
           var outer = { i: 0,\n\
             next: function () { this.i++; return { value: this.i, done: false }; },\n\
             return: function () { log.push(\"outer\"); return {}; } };\n\
           return Iterator.prototype.flatMap.call(outer, function (v) {\n\
             return { j: 0,\n\
               next: function () { this.j++; return { value: v * 10 + this.j, done: false }; },\n\
               return: function () { log.push(\"inner\"); return {}; } };\n\
           });\n\
         })();\n\
         var first = h.next().value;\n\
         gc(); gc();\n\
         var second = h.next().value;\n\
         gc(); gc();\n\
         var done = h.return().done;\n\
         [first, second, done, log.join(\"+\")].join();";
    assert_eq!(
        eval_text(&mut agent, &realm_ref, source),
        normal("\"11,12,true,inner+outer\"")
    );
}
