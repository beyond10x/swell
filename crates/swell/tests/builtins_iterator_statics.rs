//! The helpers that combine several iterators, `Iterator.concat` (`#sec-iterator.concat`),
//! `Iterator.zip` (`#sec-iterator.zip`), `Iterator.zipKeyed` (`#sec-iterator.zipkeyed`),
//! `Iterator.prototype.chunks` (`#sec-iterator.prototype.chunks`) and
//! `Iterator.prototype.windows` (`#sec-iterator.prototype.windows`), made by
//! `story:iterator-concat-zip-chunks-and-windows`: what bounds them (the memory budget for a
//! buffer, the step charge of a zip round, the close of every underlying iterator on an error
//! and none on a termination) and that they keep what they hold across a collection. The rest
//! of their behaviour is held by test262 (`built-ins/Iterator`). Run also with the feature
//! `collect-every-safe-point`, which collects at every safe point.
#![cfg(test)]

use crate::support;

use support::host::{agent, agent_with, limits, realm};
use support::script::{Outcome, eval, eval_text};
use swell::{Outcome as HostOutcome, Termination};

/// The room of the memory budget above the reading of an agent that ran its setup and collected:
/// 3 MiB, which is over the 1 MiB of garbage a collection lets pass (`MIN_TRIGGER_BYTES`) and
/// leaves 2 MiB, 131,072 values, for a buffer; with the feature `collect-every-safe-point`
/// nothing is garbage and 8 KiB, 512 values, are room enough: every call collects, so the room
/// stays small.
const MEMORY_ROOM: u64 = if cfg!(feature = "collect-every-safe-point") {
    8 * 1024
} else {
    3 * 1024 * 1024
};

/// An endless iterator whose `next` is a builtin (an Array Iterator over an array-like of
/// 2^32 - 1 elements), so that a round of a helper over it runs no instruction.
const ENDLESS: &str = "function endless() {\n\
       return Array.prototype.values.call({ length: 4294967295 });\n\
     }\n\
     true;";

/// The agent of the memory runs: its budget is the reading of a twin agent after the setup and a
/// collection plus [`MEMORY_ROOM`], and it reads the same after its own setup and a collection,
/// so no arena grows between the reading and the run.
fn budgeted(setup: &str) -> (swell::Agent<support::host::TestHost>, swell::Realm) {
    let mut twin = agent().unwrap();
    let twin_realm = realm(&mut twin);
    assert_eq!(
        eval_text(&mut twin, &twin_realm, setup),
        Outcome::Normal("true".to_string())
    );
    twin.collect().unwrap();
    let heap = twin.heap_bytes().unwrap();
    let mut room = limits();
    room.memory_bytes = heap + MEMORY_ROOM;
    let mut agent = agent_with(room).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, setup),
        Outcome::Normal("true".to_string())
    );
    agent.collect().unwrap();
    assert_eq!(
        agent.heap_bytes().unwrap(),
        heap,
        "the twin's reading after the setup and a collection"
    );
    (agent, realm)
}

/// `#sec-iterator.prototype.chunks` step 8.a.iv and `#sec-iterator.prototype.windows` step
/// 9.a.iii: the buffer of a helper grows by a value per round, and each growth is charged to
/// the memory budget before it is made (`docs/design/engine.md`, "Memory budget"). `chunks` and
/// `windows` of 2^32 - 1 over an endless iterator end in `Terminated(MemoryBudget)`, not in an
/// allocation failure and not in the step budget (1,000,000 steps, which the rounds do not
/// reach before the budget does), and the agent runs the next entry: after a collection the
/// script `1` answers `Normal(1)` and the control, a `chunks(3)` and a `windows(3)` of the same
/// iterator, their first array of 3.
#[test]
fn a_chunk_buffer_is_charged_to_the_memory_budget() {
    let (mut agent, realm) = budgeted(ENDLESS);
    for (call, control) in [
        ("chunks", "endless().chunks(3).next().value.length;"),
        ("windows", "endless().windows(3).next().value.length;"),
    ] {
        let source = format!("endless().{call}(4294967295).next();");
        let before = agent.heap_bytes().unwrap();
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            Outcome::Terminated(Termination::MemoryBudget),
            "{source}"
        );
        println!(
            "{source}: heap {before} before, {} at the termination, {} steps",
            agent.heap_bytes().unwrap(),
            agent.last_entry_steps().unwrap()
        );
        agent.collect().unwrap();
        assert_eq!(
            eval_text(&mut agent, &realm, "1"),
            Outcome::Normal("1".to_string()),
            "after {source}"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, control),
            Outcome::Normal("3".to_string()),
            "the control after {source}"
        );
    }
}

/// The counts of the zip test, per mode: every instruction is a safe point and a collection in
/// the mode `collect-every-safe-point`, so the counts there are a seventh of the default's.
/// `MANY` iterators in the long round, `FEW` in the short one, the iterator number `THROW_AT`
/// throws, `SPAN` is the difference of the two rounds.
const COLLECTING: bool = cfg!(feature = "collect-every-safe-point");
const FEW: u32 = if COLLECTING { 4 } else { 10 };
const MANY: u32 = if COLLECTING { 24 } else { 200 };
const THROW_AT: u32 = if COLLECTING { 17 } else { 149 };
const SPAN: u64 = (MANY - FEW) as u64;

/// The script of the zip test: `MANY` and `THROW_AT` put in.
fn shared() -> String {
    SHARED
        .replace("THROW_AT", &THROW_AT.to_string())
        .replace("MANY", &MANY.to_string())
}

/// The iterables of the zips below: `shared` is one iterable whose `[Symbol.iterator]` makes
/// an iterator `i` with the number of its opening, so `MANY` openings are `MANY` iterators; the
/// iterator number `throwAt` throws from `next`, the others answer their number; every
/// `return` is logged by its number in `log`.
const SHARED: &str = "var log = [], opened = 0, throwAt = THROW_AT;\n\
     var proto = {\n\
       next: function () {\n\
         if (this.i === throwAt) throw new Error(\"boom\");\n\
         return { value: this.i, done: false };\n\
       },\n\
       \"return\": function () { log.push(this.i); return {}; }\n\
     };\n\
     var shared = {};\n\
     shared[Symbol.iterator] = function () {\n\
       var it = Object.create(proto);\n\
       it.i = opened++;\n\
       return it;\n\
     };\n\
     var many = new Array(MANY).fill(shared);\n\
     true;";

/// The steps of the entry `source` after the entries `setup` ran in one agent.
fn steps_after(setup: &[&str], source: &str) -> u64 {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    for entry in setup {
        let outcome = eval(&mut agent, &realm, entry);
        assert!(matches!(outcome, HostOutcome::Normal(_)), "{outcome:?}");
    }
    // Read right after `evaluate_script`: reading the answer is an entry of its own.
    let outcome = eval(&mut agent, &realm, source);
    assert!(matches!(outcome, HostOutcome::Normal(_)), "{outcome:?}");
    agent.last_entry_steps().unwrap()
}

/// The steps of the first `next` of a zip over `n` Array Iterators of one element each, opened
/// by an earlier entry, so that the entry holds the round only.
fn steps_of_a_round(n: u32) -> u64 {
    let make = format!("var z = Iterator.zip(new Array({n}).fill([1, 2]));\ntrue;");
    steps_after(&[&make], "z.next();")
}

/// `#sec-iteratorzip`, the round of the closure: `zip` charges one step per underlying
/// iterator in each round, before the call of its `next`, beside the step the call path charges
/// for the call (a builtin `next`, which runs no instruction) and the one `CreateArrayFromList`
/// charges for the element. One round over `MANY` Array Iterators costs at least 3 steps per
/// iterator more than one over `FEW` (`ROUND_MIN`), and at most 6 more (the charge of the
/// helper's own `next` and of the result are the same for both).
///
/// `#sec-iteratorcloseall`: a zip of `MANY` iterables (200 in the default mode) whose number
/// `THROW_AT` (149) throws from `next` closes every iterator still in `openIters`, the others
/// (numbers 199 down to 150 and 148 down to 0), in reverse order, once each, and not the one that
/// threw; the error `zip` throws is the one `next` threw. The steps of that entry are within
/// `CLOSE_STEPS` (measured: 5,508 in the default mode): a step per iterator before its call and
/// the calls of `return`, not a quadratic number.
#[test]
fn zip_charges_a_step_per_iterator_and_closes_all_in_reverse_on_an_error() {
    let few = steps_of_a_round(FEW);
    let many = steps_of_a_round(MANY);
    println!("a round over {MANY} iterators: {many} steps, over {FEW}: {few}");
    assert!(
        many >= few + ROUND_MIN * SPAN,
        "a round over {MANY}: {many} steps, over {FEW}: {few}"
    );
    assert!(
        many <= few + ROUND_MAX * SPAN,
        "a round over {MANY}: {many} steps, over {FEW}: {few}"
    );

    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let script = shared();
    for entry in [script.as_str(), "var z = Iterator.zip(many); true;"] {
        assert_eq!(
            eval_text(&mut agent, &realm, entry),
            Outcome::Normal("true".to_string())
        );
    }
    assert_eq!(
        eval_text(&mut agent, &realm, "log.length + \":\" + opened;"),
        Outcome::Normal(format!("\"0:{MANY}\"")),
        "the {MANY} iterables are opened and nothing is closed yet"
    );
    let outcome = eval(
        &mut agent,
        &realm,
        "var message;\ntry { z.next(); } catch (e) { message = e.message; }\nmessage;",
    );
    assert!(matches!(outcome, HostOutcome::Normal(_)), "{outcome:?}");
    let steps = agent.last_entry_steps().unwrap();
    println!("the failing round over {MANY} iterators: {steps} steps");
    assert!(steps <= CLOSE_STEPS, "{steps} steps");
    let reverse = (0..MANY)
        .rev()
        .filter(|&number| number != THROW_AT)
        .map(|number| number.to_string())
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(
        eval_text(&mut agent, &realm, "message + \"|\" + log.join();"),
        Outcome::Normal(format!("\"boom|{reverse}\""))
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "z.return().done + \":\" + log.length;"),
        Outcome::Normal(format!("\"true:{}\"", MANY - 1)),
        "the helper is completed: `return` closes nothing more"
    );
}

/// What one more iterator adds to the steps of a round, at least and at most: the call path's
/// step of the `next` call, the step of the round and the element of `CreateArrayFromList`.
const ROUND_MIN: u64 = 3;
const ROUND_MAX: u64 = 6;

/// The steps of the failing round over 200 iterators: the bound the test states.
const CLOSE_STEPS: u64 = if COLLECTING { 2_000 } else { 20_000 };

/// The `steps_per_entry` of the termination test: the entries need a few hundred steps before the
/// spinning `next`, and each instruction of the spin is a collection in the other mode.
const ENTRY_STEPS: u64 = if COLLECTING { 250 } else { 4_000 };

/// A script whose three iterables count their `return` calls in `closes` and whose iterator
/// number 2 never answers: a `next` that loops until the step budget ends the entry.
const SPINNING: &str = "var closes = [0, 0, 0];\n\
     function over(k, spin) {\n\
       var o = {};\n\
       o[Symbol.iterator] = function () {\n\
         return {\n\
           next: function () { if (spin) for (;;) {} return { value: k, done: false }; },\n\
           \"return\": function () { closes[k]++; return {}; }\n\
         };\n\
       };\n\
       return o;\n\
     }\n\
     function plain(k, spin) {\n\
       var it = Object.create(Iterator.prototype);\n\
       it.next = function () { if (spin) for (;;) {} return { value: k, done: false }; };\n\
       it[\"return\"] = function () { closes[k]++; return {}; };\n\
       return it;\n\
     }\n\
     true;";

/// HOST-280, `docs/design/engine.md` "A termination closes nothing": a budget stop inside a
/// round runs no `return`. The step budget ends the entry inside the `next` of the third
/// iterator of a `zip` and of a `zipKeyed` (the first two answered their values in that round),
/// inside the `next` of the second iterable of a `concat` (the first is empty) and inside the `next` of the iterator
/// a `chunks` and a `windows` read; every counter of `return` stays at 0 right after, after
/// `return()` of the helper (completed, so it closes nothing) and after a collection, and the
/// agent runs the next entry.
#[test]
fn a_termination_in_a_zip_round_runs_no_return() {
    let mut small = limits();
    small.steps_per_entry = ENTRY_STEPS;
    let mut agent = agent_with(small).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, SPINNING),
        Outcome::Normal("true".to_string())
    );
    for (name, make) in [
        (
            "zip",
            "Iterator.zip([over(0, false), over(1, false), over(2, true)])",
        ),
        (
            "zipKeyed",
            "Iterator.zipKeyed({ a: over(0, false), b: over(1, false), c: over(2, true) })",
        ),
        ("concat", "Iterator.concat([], over(1, true))"),
        ("chunks", "plain(0, true).chunks(2)"),
        ("windows", "plain(0, true).windows(2)"),
    ] {
        let source = format!("var h = {make};\nh.next();");
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            Outcome::Terminated(Termination::StepBudget),
            "{name}"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, "closes.join();"),
            Outcome::Normal("\"0,0,0\"".to_string()),
            "{name}: right after the termination"
        );
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "h.return().done + \":\" + closes.join();"
            ),
            Outcome::Normal("\"true:0,0,0\"".to_string()),
            "{name}: after return() of the completed helper"
        );
        agent.collect().unwrap();
        assert_eq!(
            eval_text(&mut agent, &realm, "closes.join();"),
            Outcome::Normal("\"0,0,0\"".to_string()),
            "{name}: after a collection"
        );
    }
}

/// The iterables of the collection test: `rows(n, length)` is an iterable whose iterator answers
/// `length` fresh objects `{ v: n * 10 + i }`; `outer(count)` an iterable of `count` such
/// iterables, each made when it is asked for and held by nothing else; `flat` and `drain` write
/// what a helper answers as text.
const ROWS: &str = "function rows(n, length) {\n\
       var o = {};\n\
       o[Symbol.iterator] = function () {\n\
         var i = 0;\n\
         return { next: function () { i++; return { value: { v: n * 10 + i }, done: i > length }; } };\n\
       };\n\
       return o;\n\
     }\n\
     function outer(count) {\n\
       var o = {};\n\
       o[Symbol.iterator] = function () {\n\
         var k = 0;\n\
         return { next: function () { k++; return { value: rows(k, k + 1), done: k > count }; } };\n\
       };\n\
       return o;\n\
     }\n\
     function pad(a, b, c) { return [{ p: a }, { p: b }, { p: c }]; }\n\
     function flat(list) {\n\
       var out = [];\n\
       for (var i = 0; i < list.length; i++) {\n\
         var x = list[i];\n\
         out.push(x.v !== undefined ? x.v : x.p);\n\
       }\n\
       return out.join();\n\
     }\n\
     function drain(it) {\n\
       var out = \"\";\n\
       for (var r = it.next(); !r.done; r = it.next()) out += \"[\" + flat(r.value) + \"]\";\n\
       return out;\n\
     }\n\
     function drainKeyed(it) {\n\
       var out = \"\";\n\
       for (var r = it.next(); !r.done; r = it.next()) {\n\
         var keys = Object.keys(r.value), parts = [];\n\
         for (var i = 0; i < keys.length; i++) {\n\
           var x = r.value[keys[i]];\n\
           parts.push(keys[i] + \":\" + (x.v !== undefined ? x.v : x.p));\n\
         }\n\
         out += \"{\" + parts.join() + \"}\";\n\
       }\n\
       return out;\n\
     }\n\
     function drainValues(it) {\n\
       var out = [];\n\
       for (var r = it.next(); !r.done; r = it.next()) out.push(r.value.v);\n\
       return out.join();\n\
     }\n\
     true;";

/// `docs/design/engine.md`, decision 3, "Iterators held by a builtin", item 1, and the helper
/// object (`builtins/iterator/helper.rs`): what a helper of this group holds across a call into
/// script is kept where the collector finds it, as an agent that collects at every safe point
/// (the feature `collect-every-safe-point`) reads it back: the iterables `outer` makes, held by
/// nothing but the helper's state while the others open; the iterator records of `concat`,
/// `zip` and `zipKeyed` and the values of a round that only the helper and the result of `next`
/// hold; the padding objects only the state holds after the options and the padding iterable
/// are gone; the buffers of `chunks` and `windows`. Each case answers the text of its list with and
/// without the collection at every safe point.
#[test]
fn the_helpers_keep_their_handles_and_values_across_a_collection() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, ROWS),
        Outcome::Normal("true".to_string())
    );
    for &(source, expected) in if COLLECTING { COLLECTED_CASES } else { CASES } {
        let wrapped = format!(
            "var answer;\ntry {{ answer = {}; }} catch (e) {{ answer = e.name; }}\nanswer;",
            source.trim_end_matches(';')
        );
        assert_eq!(
            eval_text(&mut agent, &realm, &wrapped),
            Outcome::Normal(format!("\"{expected}\"")),
            "{source}"
        );
    }
}

/// The cases of the collection test, in the default mode: a script and the text it answers.
const CASES: &[(&str, &str)] = &[
    ("drain(Iterator.zip(outer(3)));", "[11,21,31][12,22,32]"),
    (
        "drain(Iterator.zip(outer(3), { mode: \"longest\", padding: pad(7, 8, 9) }));",
        "[11,21,31][12,22,32][7,23,33][7,8,34]",
    ),
    (
        "drain(Iterator.zip(outer(2), { mode: \"strict\" }));",
        "TypeError",
    ),
    (
        "drainKeyed(Iterator.zipKeyed({ a: rows(1, 2), b: rows(2, 3) }, \
         { mode: \"longest\", padding: { a: { p: 7 }, b: { p: 8 } } }));",
        "{a:11,b:21}{a:12,b:22}{a:7,b:23}",
    ),
    (
        "drainValues(Iterator.concat(rows(1, 2), rows(2, 2), rows(3, 1)));",
        "11,12,21,22,31",
    ),
    (
        "drain(Iterator.from(rows(1, 5)).chunks(2));",
        "[11,12][13,14][15]",
    ),
    (
        "drain(Iterator.from(rows(1, 4)).windows(3));",
        "[11,12,13][12,13,14]",
    ),
    (
        "drain(Iterator.from(rows(1, 2)).windows(3, \"allow-partial\"));",
        "[11,12]",
    ),
];

/// The cases of the collection test with a collection at every safe point: one of each kind, on
/// the smallest input that holds it (a collection costs the same at each of the instructions
/// the scripts run, so the work is a seventh of the default's).
const COLLECTED_CASES: &[(&str, &str)] = &[
    (
        "drain(Iterator.zip(outer(2), { mode: \"longest\", padding: pad(7, 8, 9) }));",
        "[11,21][12,22][7,23]",
    ),
    (
        "drainKeyed(Iterator.zipKeyed({ a: rows(1, 1), b: rows(2, 2) }, \
         { mode: \"longest\", padding: { a: { p: 7 }, b: { p: 8 } } }));",
        "{a:11,b:21}{a:7,b:22}",
    ),
    (
        "drainValues(Iterator.concat(rows(1, 1), rows(2, 1), rows(3, 1)));",
        "11,21,31",
    ),
    ("drain(Iterator.from(rows(1, 3)).chunks(2));", "[11,12][13]"),
    (
        "drain(Iterator.from(rows(1, 3)).windows(2));",
        "[11,12][12,13]",
    ),
];
