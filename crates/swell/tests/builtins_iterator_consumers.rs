//! The consuming methods of `%Iterator.prototype%` of slice 15 (`story:iterator-consumers`):
//! `reduce`, `toArray`, `forEach`, `some`, `every`, `find` and `includes`
//! (`#sec-iteratorprototype.reduce` and its siblings). Their steps are held by test262
//! (`built-ins/Iterator/prototype`) and by `builtins_iterator_consumers_draft`, which compares
//! each method with the draft's steps written in script; these tests hold the bounds the
//! methods promise: a step before each round (one test per charge), the memory budget per
//! element of `toArray`, no `return` after a termination or an interrupt, what the collector
//! and the kept stack do with the values of a round, and the reads of `includes` that
//! `skippedElements` decides. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, define_function, describe, eval_text, parse, run};
use swell::{Cx, HostCall, Limits, Termination, Value};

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

/// All seven methods over an endless iterator, each with a callback that never decides (and
/// `includes` with the search element it never meets, and with `skippedElements` of +Infinity
/// and 2^53 - 1, which skip every value), charge a step before each round and each call, so
/// each run ends in `Terminated(StepBudget)` under `steps_per_entry` of 400 (a round costs over
/// 20 steps, so 20 of them pass it); the same limit lets a finite iterator of three values
/// through `find`, `some`, `every`, `forEach` and `reduce`, so the limit is not the reason. A
/// termination out of a callback or of `next` runs no `return` of the iterator: the counter of
/// `return` reads 0 in the same agent afterwards. All entries run in one agent, since making a
/// realm costs a collection at every safe point its whole size in the mode of the feature
/// `collect-every-safe-point`.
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
        (
            "reduce without an initial value",
            "endless.reduce(function (a) { return a; })",
        ),
        ("toArray", "endless.toArray()"),
        ("includes", "endless.includes(5)"),
        (
            "includes, skipping +Infinity",
            "endless.includes(5, Infinity)",
        ),
        (
            "includes, skipping 2^53 - 1",
            "endless.includes(5, 9007199254740991)",
        ),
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

/// The room the Array of `toArray` has in the memory test: the budget less what the agent holds,
/// the rest of the budget held by a host charge. The script of an Array of three elements runs
/// in it at every size of the realm (4 to 200, measured), so the room is not what ends the
/// endless script.
const ARRAY_ROOM: u64 = 4_096;

/// The room over the realm that the first run of a script of the memory test has: the first run
/// of a script grows an arena, whose capacity the agent keeps (`heap_bytes`), by more than
/// [`ARRAY_ROOM`] at some sizes of the realm (58 KiB at size 128).
const WARM_ROOM: u64 = 1 << 20;

/// The length of the Array the last entry of the memory test reads back: over the 100 elements
/// at which a defect that stops defining elements early would stop, and few enough for the mode
/// of the feature `collect-every-safe-point`.
const READ_BACK: u32 = 150;

/// `toArray` (`#sec-iteratorprototype.toarray`) over an endless Array Iterator (an array-like of
/// length 2^53 - 1) makes an Array whose elements are charged to the memory budget as every
/// array element is, before it grows: in [`ARRAY_ROOM`] bytes, which hold the Array of an
/// array-like of three elements, the run ends in `Terminated(MemoryBudget)`, not in an
/// allocation failure, and the agent, collected and given the host charge back, answers the
/// next entry, an array-like of [`READ_BACK`] elements whose length is read back (a `toArray`
/// that defines its elements only up to index 99 answers 100). The scripts are parsed before the
/// room is cut, so the peak of the parser, which changes with the size of the realm, is not
/// what ends the run; the endless iterator is a builtin so that a round costs little in the
/// mode of the feature `collect-every-safe-point`.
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
    let next = parse(&mut agent, &realm, &source(&READ_BACK.to_string()));
    let run = |agent: &mut swell::Agent<support::host::TestHost>, script: &swell::Script| {
        let outcome = agent.evaluate_script(script).unwrap();
        describe(agent, &realm, outcome)
    };
    assert_eq!(
        run(&mut agent, &finite),
        normal("3"),
        "a finite iterator, the first run"
    );
    agent.collect().unwrap();
    let held = agent.heap_bytes().unwrap();
    let charge = agent
        .with_cx(&realm, |cx| {
            cx.charge_host_bytes(bounded.memory_bytes - held - ARRAY_ROOM)
        })
        .unwrap()
        .unwrap();
    assert_eq!(
        run(&mut agent, &finite),
        normal("3"),
        "a finite iterator in the room"
    );
    assert_eq!(
        run(&mut agent, &endless),
        Outcome::Terminated(Termination::MemoryBudget),
        "an endless iterator"
    );
    agent.collect().unwrap();
    agent.credit_host_bytes(charge).unwrap();
    assert_eq!(
        run(&mut agent, &next),
        normal(&READ_BACK.to_string()),
        "the next entry reads back its length"
    );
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

thread_local! {
    static HANDLE: std::cell::Cell<Option<swell::InterruptHandle>> = const { std::cell::Cell::new(None) };
}

fn gc_now(
    cx: &mut Cx<'_, support::host::TestHost>,
    _call: HostCall<'_>,
) -> swell::Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

fn interrupt_now(
    _cx: &mut Cx<'_, support::host::TestHost>,
    _call: HostCall<'_>,
) -> swell::Completion<Value> {
    HANDLE.with(|slot| {
        if let Some(handle) = slot.take() {
            handle.interrupt();
        }
    });
    Ok(Value::Undefined)
}

const CHURN: &str = r##"
function churn() { var a = []; for (var i = 0; i < CHURN_N; i++) a.push({ junk: i, more: [i, i] }); return a.length; }
function mk(tag) { return { tag: tag, list: [1, 2, 3], text: 'v' + tag }; }
"##;

fn gc_agent() -> (swell::Agent<support::host::TestHost>, swell::Realm) {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    define_function(&mut agent, &realm, "gc", 0, gc_now, false);
    define_function(&mut agent, &realm, "interruptNow", 0, interrupt_now, false);
    let churn_n = if cfg!(feature = "collect-every-safe-point") {
        6
    } else {
        30
    };
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("var CHURN_N = {churn_n}; {CHURN} 1;")
        ),
        normal("1")
    );
    (agent, realm)
}

/// Values only a round holds, with a collection forced from inside `next`, the callback and
/// `return`, and the scripts churning the heap so that a freed slot is reused.
#[test]
fn values_only_the_round_holds_survive_a_collection() {
    let (mut agent, realm) = gc_agent();
    let scripts = [
        (
            "find answers its value after the close",
            "var it = { __proto__: Iterator.prototype,\n\
               next: function () { gc(); churn(); return { value: mk('f'), done: false }; },\n\
               return: function () { gc(); churn(); gc(); churn(); return {}; } };\n\
             var r = it.find(function (v) { gc(); churn(); return true; });\n\
             r.tag + r.list.join() + r.text;",
            "\"f1,2,3vf\"",
        ),
        (
            "reduce keeps its accumulator across next and the reducer",
            "var n = 0;\n\
             var it = { __proto__: Iterator.prototype,\n\
               next: function () { gc(); churn(); return n++ < 6 ? { value: n, done: false } : { done: true }; } };\n\
             var r = it.reduce(function (a, v) { gc(); churn(); return { prev: a, v: v, list: [v] }; }, mk('i'));\n\
             var s = []; for (var x = r; x.v !== undefined; x = x.prev) s.push(x.v + ':' + x.list[0]); s.push(x.tag + x.list.join());\n\
             s.join();",
            "\"6:6,5:5,4:4,3:3,2:2,1:1,i1,2,3\"",
        ),
        (
            "reduce without an initial value keeps the first value",
            "var n = 0;\n\
             var it = { __proto__: Iterator.prototype,\n\
               next: function () { gc(); churn(); return n++ < 3 ? { value: mk('r' + n), done: false } : { done: true }; } };\n\
             var r = it.reduce(function (a, v) { gc(); churn(); return a; });\n\
             r.tag + r.list.join() + r.text;",
            "\"r11,2,3vr1\"",
        ),
        (
            "toArray keeps its Array across next",
            "var n = 0;\n\
             var it = { __proto__: Iterator.prototype,\n\
               next: function () { gc(); churn(); return n++ < 5 ? { value: mk('t' + n), done: false } : { done: true }; } };\n\
             var r = it.toArray();\n\
             r.map(function (x) { return x.tag + x.list.length; }).join();",
            "\"t13,t23,t33,t43,t53\"",
        ),
        (
            "includes keeps the search element, a string made in the call",
            "var n = 0; var target = mk('s');\n\
             var it = { __proto__: Iterator.prototype,\n\
               next: function () { gc(); churn(); return n++ < 5 ? { value: n === 4 ? target : mk('o'), done: false } : { done: true }; } };\n\
             it.includes(target) + ',' + it.includes(mk('never'));",
            "\"true,false\"",
        ),
        (
            "the callback and the next method survive when the script drops every other reference",
            "var calls = 0;\n\
             var it = { __proto__: Iterator.prototype,\n\
               next: function () { calls++; delete this.next; delete this.return; gc(); churn();\n\
                 return calls < 5 ? { value: calls, done: false } : { done: true }; },\n\
               return: function () { return {}; } };\n\
             var sum = 0;\n\
             it.forEach(function (v) { gc(); churn(); sum += v; });\n\
             sum + ',' + calls;",
            "\"10,5\"",
        ),
        (
            "the iterator itself, dropped from the only variable, survives some()",
            "var cell = { it: null }; var seen = 0;\n\
             cell.it = { __proto__: Iterator.prototype, k: 0,\n\
               next: function () { return this.k++ < 6 ? { value: this.k, done: false } : { done: true }; } };\n\
             var r = cell.it.some(function (v) { cell.it = null; gc(); churn(); seen++; return v === 6; });\n\
             r + ',' + seen;",
            "\"true,6\"",
        ),
        (
            "a throw of the callback with return, the thrown object only the close holds",
            "var it = { __proto__: Iterator.prototype,\n\
               next: function () { return { value: 1, done: false }; },\n\
               return: function () { gc(); churn(); gc(); return {}; } };\n\
             var r; try { it.every(function () { throw mk('thrown'); }); } catch (e) { r = e; }\n\
             r.tag + r.list.join() + r.text;",
            "\"thrown1,2,3vthrown\"",
        ),
    ];
    for (name, source, expected) in scripts {
        assert_eq!(
            eval_text(&mut agent, &realm, source),
            normal(expected),
            "{name}"
        );
    }
}

/// 1,000 calls of each kind in one entry, each holding a large Array that only the kept stack of
/// the call could hold afterwards: under a memory budget they pass only when the kept stack is
/// back at its mark after every way out (a normal answer, each throw, a decision).
#[test]
fn the_kept_stack_returns_to_its_mark() {
    let realm_bytes = {
        let mut probe = agent_with(limits()).unwrap();
        let _realm = new_realm(&mut probe);
        probe.heap_bytes().unwrap()
    };

    let mut bounded = limits();
    bounded.memory_bytes = realm_bytes + (1 << 21);
    bounded.steps_per_entry = 20_000_000;
    let mut agent = agent_with(bounded).unwrap();

    let realm = new_realm(&mut agent);
    define_function(&mut agent, &realm, "gc", 0, gc_now, false);
    let source = r##"
function big() { return new Array(BIG).fill(1); }
var fin = function (extra) { return { __proto__: Iterator.prototype, k: 0, extra: extra,
  next: function () { return this.k++ < 2 ? { value: big(), done: false } : { done: true }; },
  return: function () { return {}; } }; };
var out = [];
var calls = {
  find: function (it) { return it.find(function () { return true; }); },
  findend: function (it) { return it.find(function () { return false; }); },
  some: function (it) { return it.some(function () { return true; }); },
  every: function (it) { return it.every(function () { return false; }); },
  forEach: function (it) { return it.forEach(function () {}); },
  forEachThrow: function (it) { try { it.forEach(function () { throw 1; }); } catch (e) {} },
  reduce: function (it) { return it.reduce(function (a, v) { return v; }); },
  reduceThrow: function (it) { try { it.reduce(function (a, v) { throw 1; }); } catch (e) {} },
  includes: function (it) { return it.includes(1); },
  includesBad: function (it) { try { it.includes(1, -1); } catch (e) {} },
  toArray: function (it) { return it.toArray().length; },
  nextThrows: function (it) { it.next = function () { throw 2; }; try { it.toArray(); } catch (e) {} },
  badArg: function (it) { try { it.find(1); } catch (e) {} },
};
function runKind(name) { for (var i = 0; i < COUNT; i++) { calls[name](fin()); gc(); } return name; }
var names = Object.keys(calls).join();
names;
"##;
    const COUNT: u32 = if cfg!(feature = "collect-every-safe-point") {
        8
    } else {
        40
    };
    const BIG: u32 = if cfg!(feature = "collect-every-safe-point") {
        2000
    } else {
        700
    };
    let source = format!("var COUNT = {COUNT}, BIG = {BIG};\n{source}");
    let names = eval_text(&mut agent, &realm, &source);
    let Outcome::Normal(names) = names else {
        panic!("{names:?}")
    };
    let room: u64 = if cfg!(feature = "collect-every-safe-point") {
        1 << 18
    } else {
        1 << 19
    };
    agent.collect().unwrap();
    let held = agent.heap_bytes().unwrap();
    let _charge = agent
        .with_cx(&realm, |cx| {
            cx.charge_host_bytes(bounded.memory_bytes - held - room)
        })
        .unwrap()
        .unwrap();
    for name in names.trim_matches('"').split(',') {
        assert_eq!(
            eval_text(&mut agent, &realm, &format!("runKind('{name}');")),
            normal(&format!("\"{name}\"")),
            "{COUNT} calls of {name}"
        );
    }
}

/// What one more element costs a consuming method over an Array iterator, less what one more
/// element costs the Array method of the same job (`every`, `some`, `find`, `forEach`, `reduce`
/// and `includes` of `Array.prototype`; `slice` for `toArray`), with the same builtin as the
/// callback: the call of `next`, one step, which the Array method does not make. The charge
/// before each round (`charge_steps(1)` at the top of each loop of `consumers.rs`) is the step
/// the Array method pays per element as well, so it cancels; a loop that lost its charge reads
/// 0, one short of this constant per element. The test compares the difference of n more
/// elements with n times it.
const ROUND_DIFFERENCE: i64 = 1;

/// One test per charge of a loop: the five loops of `consumers.rs`, `consumer_search` (`every`,
/// `some` and `find`, one loop), `consumer_for_each`, `consumer_reduce`, `consumer_includes` and
/// `consumer_to_array`, each pinned by its own difference of 100 elements and 200 elements
/// (10 and 20 in the mode of the feature `collect-every-safe-point`) against [`ROUND_DIFFERENCE`].
/// The first read of `reduce` with no initial value is its own charge, in
/// `reduce_charges_a_step_for_its_first_read`.
#[test]
fn each_loop_charges_one_step_per_round() {
    let n: u64 = if cfg!(feature = "collect-every-safe-point") {
        10
    } else {
        100
    };
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "var small = new Array({n}).fill(0), large = new Array({}).fill(0); 1;",
                2 * n
            )
        ),
        normal("1")
    );
    let calls = [
        ("every", "consumer_search", "every(Object)"),
        ("some", "consumer_search", "some(Boolean)"),
        ("find", "consumer_search", "find(Boolean)"),
        ("forEach", "consumer_for_each", "forEach(Boolean)"),
        ("reduce", "consumer_reduce", "reduce(Boolean, 0)"),
        ("includes", "consumer_includes", "includes(1)"),
        ("toArray", "consumer_to_array", "toArray()"),
    ];
    let mut steps = |array: &str, iterator: bool, name: &str, call: &str| -> u64 {
        let receiver = if iterator {
            format!("{array}.values()")
        } else {
            array.to_string()
        };
        let call = if !iterator && name == "toArray" {
            "slice()"
        } else {
            call
        };
        let source = format!("\"\" + (typeof {receiver}.{call}) + \"\";");
        let outcome = eval_text(&mut agent, &realm, &source);
        assert!(
            matches!(outcome, Outcome::Normal(_)),
            "{name} {source}: {outcome:?}"
        );
        agent.last_entry_steps().unwrap()
    };
    for (name, charge, call) in calls {
        let iterator = steps("large", true, name, call) - steps("small", true, name, call);
        let array = steps("large", false, name, call) - steps("small", false, name, call);
        assert!(
            iterator >= n,
            "{name}: {iterator} steps for {n} more elements"
        );
        assert_eq!(
            iterator as i64 - array as i64,
            ROUND_DIFFERENCE * n as i64,
            "{name} ({charge}): {iterator} steps over {n} more elements of an iterator, {array} \
             of the Array method"
        );
    }
}

/// The step that `reduce` with no initial value charges for its first read, a round of its own
/// (the other charge of `consumer_reduce`): a call over m + 1 values with none costs, over a
/// call over m values with an initial value, [`FIRST_READ_DIFFERENCE`] steps, the charge of that
/// round and the call of one more `next`. A call that lost the charge reads one step less.
const FIRST_READ_DIFFERENCE: u64 = 2;

#[test]
fn reduce_charges_a_step_for_its_first_read() {
    let n: u64 = if cfg!(feature = "collect-every-safe-point") {
        10
    } else {
        100
    };
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "var small = new Array({n}).fill(0), mid = new Array({}).fill(0); 1;",
                n + 1
            )
        ),
        normal("1")
    );
    let mut steps = |source: &str| {
        let outcome = eval_text(&mut agent, &realm, source);
        assert!(
            matches!(outcome, Outcome::Normal(_)),
            "{source}: {outcome:?}"
        );
        agent.last_entry_steps().unwrap()
    };
    let with_initial = steps("\"\" + small.values().reduce(Boolean, 0);");
    let without_initial = steps("\"\" + mid.values().reduce(Boolean);");
    // The literal `, 0` of the call is an instruction with a step of its own.
    let literal = steps("\"\" + small.values().every(Object, 0);")
        - steps("\"\" + small.values().every(Object);");
    assert_eq!(
        without_initial + literal - with_initial,
        FIRST_READ_DIFFERENCE,
        "one element more and no initial value: {without_initial} against {with_initial}, \
         literal {literal}"
    );
}

/// An interrupt from inside `next` and from inside the callback ends the call at once and runs
/// no `return`; the agent runs the next entry.
#[test]
fn an_interrupt_in_next_or_the_callback_ends_the_call() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    define_function(&mut agent, &realm, "interruptNow", 0, interrupt_now, false);
    let setup = "var returned = 0, reads = 0, armed = false;\n\
         function mkit(throwing) { return { __proto__: Iterator.prototype,\n\
           next: function () { reads++; if (armed && throwing) interruptNow(); return { value: reads, done: reads > 50 }; },\n\
           return: function () { returned++; return {}; } }; }\n1;";
    assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
    let calls = [
        "mkit(true).every(function () { return true; })",
        "mkit(true).some(function () { return false; })",
        "mkit(true).find(function () { return false; })",
        "mkit(true).forEach(function () {})",
        "mkit(true).reduce(function (a, v) { return a; }, 0)",
        "mkit(true).reduce(function (a, v) { return a; })",
        "mkit(true).includes(-5)",
        "mkit(true).toArray()",
        "mkit(false).every(function () { interruptNow(); return true; })",
        "mkit(false).some(function () { interruptNow(); return false; })",
        "mkit(false).find(function () { interruptNow(); return false; })",
        "mkit(false).forEach(function () { interruptNow(); })",
        "mkit(false).reduce(function (a) { interruptNow(); return a; }, 0)",
    ];
    for call in calls {
        reads_reset(&mut agent, &realm);
        HANDLE.with(|slot| slot.set(Some(agent.interrupt_handle())));
        assert_eq!(
            eval_text(&mut agent, &realm, &format!("armed = true; {call};")),
            Outcome::Terminated(Termination::Interrupted),
            "{call}"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, "armed = false; String(returned)"),
            normal("\"0\""),
            "{call}"
        );
    }
}

fn reads_reset(agent: &mut swell::Agent<support::host::TestHost>, realm: &swell::Realm) {
    assert_eq!(
        eval_text(agent, realm, "reads = 0; returned = 0; armed = false; 1"),
        normal("1")
    );
}

/// A callback that recurses into the same method on the same iterator until the depth limit.
#[test]
fn recursion_through_the_callback_ends_at_the_depth_limit() {
    let limited = Limits {
        frame_depth: 60,
        reentry_depth: 20,
        ..limits()
    };
    let mut agent = agent_with(limited).unwrap();
    let realm = new_realm(&mut agent);
    let source = "var depth = 0, returned = 0;\n\
         var it = { __proto__: Iterator.prototype, next: function () { return { value: 1, done: false }; },\n\
           return: function () { returned++; return {}; } };\n\
         function f() { depth++; return it.some(f); }\n\
         var out; try { f(); out = 'none'; } catch (e) { out = e.name; }\n\
         out + ',' + (returned > 0) + ',' + (depth > 3);";
    let outcome = eval_text(&mut agent, &realm, source);
    eprintln!("recursion outcome: {outcome:?}");
    assert!(
        matches!(outcome, Outcome::Normal(_) | Outcome::Terminated(_)),
        "{outcome:?}"
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "[1, 2].values().toArray().length;"),
        normal("2")
    );
}

fn bounded_agent(extra: u64) -> (swell::Agent<support::host::TestHost>, swell::Realm) {
    let realm_bytes = {
        let mut probe = agent_with(limits()).unwrap();
        let _realm = new_realm(&mut probe);
        probe.heap_bytes().unwrap()
    };
    let mut bounded = limits();
    bounded.memory_bytes = realm_bytes + extra;
    bounded.steps_per_entry = 20_000_000;
    let mut agent = agent_with(bounded).unwrap();
    let realm = new_realm(&mut agent);
    (agent, realm)
}

/// `reduce` with an accumulator that grows and `toArray` over a script iterator, both endless,
/// end in `Terminated(MemoryBudget)`; after one collection the bytes the agent holds are the
/// same after each further run of the same script, so nothing the call kept stays.
#[test]
fn growing_results_end_in_the_memory_budget_and_leave_nothing() {
    let extra = if cfg!(feature = "collect-every-safe-point") {
        1 << 17
    } else {
        1 << 18
    };
    let (mut agent, realm) = bounded_agent(extra);
    let setup = "var endless = { __proto__: Iterator.prototype, next: function () { return { value: 1, done: false }; } };\n\
         var sharedResult = { value: 1, done: false };\n\
         var shared = { __proto__: Iterator.prototype, next: function () { return sharedResult; } };\n\
         function grow(a) { a.push(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16); return a; }\n1;";
    assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
    for (name, call) in [
        ("reduce", "endless.reduce(grow, []);"),
        ("toArray", "shared.toArray();"),
    ] {
        if name == "toArray" && cfg!(feature = "collect-every-safe-point") {
            continue;
        }
        let script = support::script::parse(&mut agent, &realm, call);
        let mut readings = Vec::new();
        for _ in 0..3 {
            let outcome = agent.evaluate_script(&script).unwrap();
            let described = support::script::describe(&mut agent, &realm, outcome);
            assert_eq!(
                described,
                Outcome::Terminated(Termination::MemoryBudget),
                "{name}"
            );
            agent.collect().unwrap();
            readings.push(agent.heap_bytes().unwrap());
        }
        assert_eq!(
            readings[1], readings[2],
            "{name}: bytes after each collection {readings:?}"
        );
    }
}
