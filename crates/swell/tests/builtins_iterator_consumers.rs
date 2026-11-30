//! The consuming methods of `%Iterator.prototype%` of slice 15 (`story:iterator-consumers`):
//! `reduce`, `toArray`, `forEach`, `some`, `every`, `find` and `includes`
//! (`#sec-iteratorprototype.reduce` and its siblings). Their steps are held by test262
//! (`built-ins/Iterator/prototype`); these tests hold the bounds the methods promise: a step
//! before each round, the memory budget per element of `toArray`, no `return` after a
//! termination, and the reads of `includes` that `skippedElements` decides. Run also with the
//! feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, describe, eval_text, parse, run};
use swell::{Limits, Termination};

/// An endless iterator that is an Iterator (it inherits the methods), answers one result object
/// again and again, and counts the calls of `return`; and a finite one of three values.
const ITERATORS: &str = "var returned = 0;\n\
     var result = { value: 0, done: false };\n\
     var endless = { __proto__: Iterator.prototype,\n\
       next: function () { return result; },\n\
       return: function () { returned++; return {}; } };\n\
     var n = 0;\n\
     var finite = { __proto__: Iterator.prototype,\n\
       next: function () { return n++ < 3 ? { value: n, done: false } : { done: true }; } };\n";

/// A text of an expected normal completion.
fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

/// `find`, `some`, `every`, `forEach` and `reduce` over an endless iterator, each with a callback
/// that never decides, charge a step before each round and each callback call, so each run ends
/// in `Terminated(StepBudget)` under `steps_per_entry` of 400 (a round costs over 20 steps, so
/// 20 of them pass it); the same limit lets a finite iterator of three values through every one
/// of them, so the limit is not the reason. A termination out of a callback or of `next` runs
/// no `return` of the iterator: the counter of `return` reads 0 in the same agent afterwards.
/// All entries run in one agent, since making a realm costs a collection at every safe point
/// its whole size in the mode of the feature `collect-every-safe-point`.
#[test]
fn a_consumer_over_an_endless_iterator_ends_in_the_step_budget() {
    let few = Limits {
        steps_per_entry: 400,
        ..limits()
    };
    let mut agent = agent_with(few).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, &format!("{ITERATORS}1;")),
        normal("1")
    );
    let calls = [
        ("find", "endless.find(function () { return false; })"),
        ("some", "endless.some(function () { return false; })"),
        ("every", "endless.every(function () { return true; })"),
        ("forEach", "endless.forEach(function () {})"),
        ("reduce", "endless.reduce(function (a) { return a; }, 0)"),
    ];
    for (name, call) in calls {
        assert_eq!(
            eval_text(&mut agent, &realm, &format!("{call};")),
            Outcome::Terminated(Termination::StepBudget),
            "{name} over an endless iterator"
        );
    }
    assert_eq!(
        eval_text(&mut agent, &realm, "returned"),
        normal("0"),
        "no method called return after a termination"
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "[finite.find(function (v) { return v > 5; }), finite.some(function () { return false; }),\n\
             finite.every(function () { return true; }), finite.forEach(function () {}),\n\
             finite.reduce(function (a, b) { return a + b; }, 0)].join();"
        ),
        normal("\",false,true,,0\""),
        "a finite iterator, once exhausted, answers every method (the first method drains it)"
    );
}

/// The least room the memory test gives a script: the budget less what the agent holds, the rest
/// of the budget held by a host charge. The room doubles, up to [`MAX_ROOM`], until a script that
/// makes an Array of three elements runs in it (what a script needs to run changes with the size
/// of the realm), and the endless one then runs in that room.
const ARRAY_ROOM: u64 = 4_096;

/// The most room the memory test tries.
const MAX_ROOM: u64 = 32_768;

/// The room over the realm that the first run of a script of the memory test has: the first run
/// of a script grows an arena, whose capacity the agent keeps (`heap_bytes`), by more than a small
/// room at some sizes of the realm.
const WARM_ROOM: u64 = 1 << 20;

/// `toArray` (`#sec-iteratorprototype.toarray`) over an endless Array Iterator (an array-like of
/// length 2^53 - 1) makes an Array whose elements are charged to the memory budget as every
/// array element is, before it grows: in the least room that holds the Array of an array-like of
/// three elements the run ends in `Terminated(MemoryBudget)`, not in an allocation failure, and
/// the agent, collected and given the host charge back, answers the next entry. The scripts are
/// parsed before the room is cut, so the peak of the parser, which changes with the size of the
/// realm, is not what ends the run; the endless iterator is a builtin so that a round costs
/// little in the mode of the feature `collect-every-safe-point`.
#[test]
fn to_array_of_an_endless_iterator_ends_in_the_memory_budget() {
    let realm_bytes = {
        let mut agent = agent_with(limits()).unwrap();
        let _realm = new_realm(&mut agent);
        agent.heap_bytes().unwrap()
    };
    let mut bounded = limits();
    bounded.memory_bytes = realm_bytes + WARM_ROOM;
    let mut agent = agent_with(bounded).unwrap();
    let realm = new_realm(&mut agent);
    let source = |length: &str| {
        format!("Array.prototype.values.call({{ length: {length} }}).toArray().length;")
    };
    let finite = parse(&mut agent, &realm, &source("3"));
    let endless = parse(&mut agent, &realm, &source("9007199254740991"));
    let next = parse(&mut agent, &realm, &source("2"));
    let run = |agent: &mut swell::Agent<support::host::TestHost>, script: &swell::Script| {
        let outcome = agent.evaluate_script(script).unwrap();
        describe(agent, &realm, outcome)
    };
    assert_eq!(run(&mut agent, &finite), normal("3"), "a finite iterator");
    let mut room = ARRAY_ROOM;
    let charge = loop {
        agent.collect().unwrap();
        let held = agent.heap_bytes().unwrap();
        let charge = agent
            .with_cx(&realm, |cx| {
                cx.charge_host_bytes(bounded.memory_bytes - held - room)
            })
            .unwrap()
            .unwrap();
        let outcome = run(&mut agent, &finite);
        if outcome == normal("3") {
            break charge;
        }
        agent.collect().unwrap();
        agent.credit_host_bytes(charge).unwrap();
        assert!(
            room < MAX_ROOM,
            "a finite iterator needs over {MAX_ROOM} bytes: {outcome:?} with {held} held of {}",
            bounded.memory_bytes
        );
        room *= 2;
    };
    assert_eq!(
        run(&mut agent, &endless),
        Outcome::Terminated(Termination::MemoryBudget),
        "an endless iterator"
    );
    agent.collect().unwrap();
    agent.credit_host_bytes(charge).unwrap();
    assert_eq!(run(&mut agent, &next), normal("2"), "the next entry");
}

/// `includes` (`#sec-iteratorprototype.includes`) with `skippedElements`: the iterator of 1s
/// that counts its reads and its calls of `return` is closed after the first value that matches
/// once the skipped ones are read, so `skippedElements` 2 reads two values more than 0 does;
/// `+Infinity` skips every value, reads the finite iterator to its end and answers false with
/// no call of `return` (exhaustion does not close); a negative or too large count is a
/// `RangeError`, a count that is no integral Number a `TypeError`, each after the iterator is
/// closed without a read of its `next`.
#[test]
fn includes_with_skipped_elements_reads_and_closes_as_the_draft_says() {
    let source = "var reads = 0, closes = 0;\n\
         function ones(limit) {\n\
           return { __proto__: Iterator.prototype,\n\
             get next() { var n = 0; return function () { reads++; n++;\n\
               return n > limit ? { done: true } : { value: 1, done: false }; }; },\n\
             return: function () { closes++; return {}; } };\n\
         }\n\
         function state() { return reads + '/' + closes; }\n\
         function thrown(skipped) {\n\
           reads = closes = 0;\n\
           try { ones(9).includes(1, skipped); return 'none'; }\n\
           catch (e) { return e.name + ':' + state(); }\n\
         }\n\
         var out = [];\n\
         out.push(ones(9).includes(1, 0), state());\n\
         reads = closes = 0;\n\
         out.push(ones(9).includes(1, 2), state());\n\
         reads = closes = 0;\n\
         out.push(ones(3).includes(1, Infinity), state());\n\
         out.push(thrown(-1), thrown(-Infinity), thrown(Math.pow(2, 53)), thrown(0.5),\n\
                  thrown(NaN), thrown('1'), thrown(null));\n\
         out.join();";
    assert_eq!(
        run(limits(), source),
        normal(
            "\"true,1/1,true,3/1,false,4/0,\
             RangeError:0/1,RangeError:0/1,RangeError:0/1,TypeError:0/1,\
             TypeError:0/1,TypeError:0/1,TypeError:0/1\""
        )
    );
}
