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

/// The agent of the memory runs: its budget is the reading of a twin agent after the setup, a
/// run of each script of `warm`, a parse of each script of `parsed` and a collection plus
/// [`MEMORY_ROOM`], and it reads the same after its own setup, the same runs and parses and a
/// collection, so no arena grows between the reading and the run. The runs of `warm` (each
/// answers `expected`) and the parses of `parsed` (the scripts the test runs later, under the
/// budget) grow an arena once where the realm leaves it full, so that a later parse or run of
/// them in [`MEMORY_ROOM`] takes slots that are free.
fn budgeted(
    setup: &str,
    warm: &[(&str, &str)],
    parsed: &[&str],
) -> (swell::Agent<support::host::TestHost>, swell::Realm) {
    let prepare = |agent: &mut swell::Agent<support::host::TestHost>, realm: &swell::Realm| {
        assert_eq!(
            eval_text(agent, realm, setup),
            Outcome::Normal("true".to_string())
        );
        for &(source, expected) in warm {
            assert_eq!(
                eval_text(agent, realm, source),
                Outcome::Normal(expected.to_string()),
                "{source}"
            );
        }
        for source in parsed {
            support::script::parse(agent, realm, source);
        }
    };
    let heap = support::host::realm_room(prepare).bytes;
    let mut room = limits();
    room.memory_bytes = heap + MEMORY_ROOM;
    let mut agent = agent_with(room).unwrap();
    let realm = realm(&mut agent);
    prepare(&mut agent, &realm);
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
    let controls = [
        ("chunks", "endless().chunks(3).next().value.length;"),
        ("windows", "endless().windows(3).next().value.length;"),
    ];
    let ended = controls.map(|(call, _)| format!("endless().{call}(4294967295).next();"));
    let (mut agent, realm) = budgeted(
        ENDLESS,
        &[("1", "1"), (controls[0].1, "3"), (controls[1].1, "3")],
        &[&ended[0], &ended[1]],
    );
    for ((_, control), source) in controls.into_iter().zip(ended) {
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

/// The counts of the zip close test, per mode: every instruction is a safe point and a collection in
/// the mode `collect-every-safe-point`, so the counts there are a seventh of the default's.
/// `MANY` iterators in the round that fails, the iterator number `THROW_AT` throws.
const COLLECTING: bool = cfg!(feature = "collect-every-safe-point");
const MANY: u32 = if COLLECTING { 24 } else { 200 };
const THROW_AT: u32 = if COLLECTING { 17 } else { 149 };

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

/// The sizes of the step pins, per mode: the pin reads the difference of the steps over `MORE`
/// items and over `LESS`, so that what the first `next` costs besides the items (the call of the
/// method, the entry, the helper's `next`) cancels. `GAP` is the number of items between them.
const LESS: u32 = if COLLECTING { 4 } else { 10 };
const MORE: u32 = if COLLECTING { 24 } else { 110 };
const GAP: i64 = (MORE - LESS) as i64;

/// One step pin: a helper over `n` items, a loop in script that calls by hand what the helper
/// calls, and the same loop without the calls.
struct Pin {
    name: &'static str,
    /// The entry that makes the source of `n` items, for the helper and for both loops.
    source: fn(u32) -> String,
    /// The entry the helper needs besides the source (an opened zip); empty for none.
    open: fn(u32) -> String,
    /// The entry that runs the first `next` of the helper over `n` items.
    helper: fn(u32) -> String,
    /// The entry of the loop that makes by hand the calls the helper makes to the source.
    by_hand: fn(u32) -> String,
    /// The same loop with the calls left out: it reads what the calls would use.
    bare: fn(u32) -> String,
}

/// What the helper of `pin` charges for one item beyond the calls it makes, in steps: the
/// difference of its steps over `MORE` items and over `LESS`, less the same difference of the
/// loop that makes the calls by hand, plus the same of the loop without the calls, all divided by
/// `GAP`. The loop in script pays for each call the call path's step and the call instruction's,
/// and for its own compare, increment and reads, which the loop without the calls pays too; so
/// what is left is what the helper pays besides the call path's step (which a change of what a
/// call costs would move in both) less the call instruction's own step.
fn beyond_by_hand(pin: &Pin) -> i64 {
    let steps = |n: u32, entry: &dyn Fn(u32) -> String, open: bool| -> i64 {
        let source = (pin.source)(n);
        let opened = (pin.open)(n);
        let entry = entry(n);
        let mut setup = vec![source.as_str()];
        if open && !opened.is_empty() {
            setup.push(opened.as_str());
        }
        i64::try_from(steps_after(&setup, &entry)).unwrap()
    };
    let helper = steps(MORE, &pin.helper, true) - steps(LESS, &pin.helper, true);
    let by_hand = steps(MORE, &pin.by_hand, false) - steps(LESS, &pin.by_hand, false);
    let bare = steps(MORE, &pin.bare, false) - steps(LESS, &pin.bare, false);
    println!(
        "{}: over {GAP} more items the helper costs {helper} steps, the loop {by_hand}, the loop without the calls {bare}",
        pin.name
    );
    let beyond = helper - by_hand + bare;
    assert_eq!(
        beyond % GAP,
        0,
        "{}: {helper} - {by_hand} + {bare}",
        pin.name
    );
    beyond / GAP
}

/// `n` Array Iterators of two values each, in `its`.
fn array_iterators(n: u32) -> String {
    format!("var its = [];\nfor (var i = 0; i < {n}; i++) its.push([1, 2].values());\ntrue;")
}

/// The loop in script that calls `next` of each of `its` once.
fn step_each(n: u32) -> String {
    format!("for (var i = 0; i < {n}; i++) its[i].next();")
}

/// [`step_each`] without the calls: it reads `next` of each and calls nothing.
fn read_each(n: u32) -> String {
    format!("for (var i = 0; i < {n}; i++) its[i].next;")
}

/// `n` empty arrays, in `e`.
fn empty_arrays(n: u32) -> String {
    format!("var e = new Array({n}).fill([]);\ntrue;")
}

/// The pin of a round of `zip`: one step before the call of each iterator's `next`
/// (`statics.rs`, `zip_step`) and one for each element `CreateArrayFromList` makes
/// (`make_array`).
const ZIP: Pin = Pin {
    name: "zip",
    source: array_iterators,
    open: |_| "var z = Iterator.zip(its);\ntrue;".to_string(),
    helper: |_| "z.next();".to_string(),
    by_hand: step_each,
    bare: read_each,
};

/// What `zip` charges per iterator beyond the loop in script (`beyond_by_hand`), in steps. The
/// helper pays 3 for an iterator: the round's step (`zip_step`), the call path's step for `next`
/// and the element's step of `CreateArrayFromList` (`make_array`). The loop in script pays 3 for
/// the same call: the call path's step and 2 for the call instruction. What is left of the
/// helper is the round's step and the element's step, 2, against the call instruction's 2: the
/// constant is 0, and it reads -1 when either charge of the helper is removed.
const ZIP_ITER_BEYOND: i64 = 0;

/// `#sec-iteratorzip`, the round of the closure: `zip` charges one step per underlying iterator
/// in each round, before the call of its `next`, beside the step the call path charges for the
/// call and the one `CreateArrayFromList` charges for the element: the steps of a round over
/// `MORE` iterators minus those over `LESS`, less the same of a loop in script that calls `next`
/// of each by hand, are `ZIP_ITER_BEYOND` for each iterator more (`beyond_by_hand`).
///
/// `#sec-iteratorcloseall`: a zip of `MANY` iterables (200 in the default mode) whose number
/// `THROW_AT` (149) throws from `next` closes every iterator still in `openIters`, the others
/// (numbers 199 down to 150 and 148 down to 0), in reverse order, once each, and not the one that
/// threw; the error `zip` throws is the one `next` threw. The steps of that entry are within
/// `CLOSE_STEPS` (measured: 5,508 in the default mode): a step per iterator before its call and
/// the calls of `return`, not a quadratic number.
#[test]
fn zip_charges_a_step_per_iterator_and_closes_all_in_reverse_on_an_error() {
    assert_eq!(beyond_by_hand(&ZIP), ZIP_ITER_BEYOND, "a round of zip");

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

/// The pin of a round of `zipKeyed`: the same steps as `zip`, with one for each property
/// `finishResults` defines (`keyed_results`) in place of the one for each element.
const ZIP_KEYED: Pin = Pin {
    name: "zipKeyed",
    source: |n| {
        format!(
            "{}\nvar o = {{}};\nfor (var i = 0; i < {n}; i++) o['k' + i] = [1, 2];\ntrue;",
            array_iterators(n)
        )
    },
    open: |_| "var z = Iterator.zipKeyed(o);\ntrue;".to_string(),
    helper: |_| "z.next();".to_string(),
    by_hand: step_each,
    bare: read_each,
};

/// What `zipKeyed` charges per key beyond the loop in script (`beyond_by_hand`), in steps: the
/// same as `zip`, 0: the round's step and the step of the property `finishResults` defines for
/// the key (`keyed_results`, where `zip` pays for the element) against the call instruction's 2.
const ZIP_KEYED_BEYOND: i64 = 0;

/// The pin of a value of `chunks`: one step before each read (`window_step`) and one for each
/// element `CreateArrayFromList` makes.
const CHUNKS: Pin = Pin {
    name: "chunks",
    source: |n| format!("var a = new Array({n}).fill(1);\ntrue;"),
    open: |_| String::new(),
    helper: |n| format!("a.values().chunks({n}).next();"),
    by_hand: |n| format!("var it = a.values();\nfor (var i = 0; i < {n}; i++) it.next();"),
    bare: |n| format!("var it = a.values();\nfor (var i = 0; i < {n}; i++) it.next;"),
};

/// What `chunks` charges per value beyond the loop in script (`beyond_by_hand`), in steps: the
/// helper pays 3 for a value (the step before the read in `window_step`, the call path's step
/// and the element's step of `CreateArrayFromList`), the loop in script 3 (the call path's step
/// and 2 for the call instruction): 0, and -1 when the step before the read is removed.
const CHUNKS_BEYOND: i64 = 0;

/// The pin of a value of `windows`: the same two steps as `chunks`.
const WINDOWS: Pin = Pin {
    name: "windows",
    source: |n| format!("var a = new Array({n}).fill(1);\ntrue;"),
    open: |_| String::new(),
    helper: |n| format!("a.values().windows({n}).next();"),
    by_hand: |n| format!("var it = a.values();\nfor (var i = 0; i < {n}; i++) it.next();"),
    bare: |n| format!("var it = a.values();\nfor (var i = 0; i < {n}; i++) it.next;"),
};

/// What `windows` charges per value beyond the loop in script (`beyond_by_hand`), in steps: the
/// same three charges as `chunks` against the same 3 of the loop: 0, and -1 when the step before
/// the read (`window_step`) is removed.
const WINDOWS_BEYOND: i64 = 0;

/// The pin of an empty iterable of `concat`: one step for the argument (`list_iterables`) and one
/// before each of its two rounds in `concat_step`, the round that opens the iterable and the
/// round that reads its end. The loop in script opens each array and reads its end by hand, and
/// the spreading of the arguments is the same in both (the loop spreads `e` into a function that
/// does nothing).
const CONCAT: Pin = Pin {
    name: "concat",
    source: empty_arrays,
    open: |_| String::new(),
    helper: |_| "Iterator.concat.apply(undefined, e).next();".to_string(),
    by_hand: |n| {
        format!(
            "(function () {{}}).apply(undefined, e);\n\
             for (var i = 0; i < {n}; i++) {{ var it = e[i][Symbol.iterator](); it.next(); }}"
        )
    },
    bare: |n| {
        format!(
            "(function () {{}}).apply(undefined, e);\n\
             for (var i = 0; i < {n}; i++) {{ var it = e[i][Symbol.iterator]; it.next; }}"
        )
    },
};

/// What `concat` charges per empty iterable beyond the loop in script (`beyond_by_hand`), in
/// steps: 3, the charges of the helper itself for one iterable: the step for the argument
/// (`list_iterables`) and the step before each of the two rounds of `concat_step`, the one that
/// opens the iterable and the one that reads its end. It reads 1 when the step before the rounds
/// is removed.
const CONCAT_BEYOND: i64 = 3;

/// Every loop of a helper charges one step before each round (the story, "Bounds"), pinned for
/// `chunks`, `windows`, `concat` and `zipKeyed` beside the pin of `zip` in the test above: each
/// constant is what the helper charges for one more item beyond a loop in script that makes the
/// same calls, so a change of what a call costs does not move it, and the removal of the charge
/// of the round does.
#[test]
fn every_round_of_a_helper_is_charged_a_step() {
    let beyond = [
        (ZIP_KEYED, ZIP_KEYED_BEYOND),
        (CHUNKS, CHUNKS_BEYOND),
        (WINDOWS, WINDOWS_BEYOND),
        (CONCAT, CONCAT_BEYOND),
    ];
    let mut failures = Vec::new();
    for (pin, expected) in &beyond {
        let read = beyond_by_hand(pin);
        println!("{}: {read} steps beyond the loop for each item", pin.name);
        if read != *expected {
            failures.push(format!("{}: {read}, expected {expected}", pin.name));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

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

// The cases below hold the draft, step by step, and the bounds of the helpers at their edges.

/// The script that every draft case starts from: `check` records a failed expectation in `fails`,
/// `mk` and `iterable` make iterators and iterables that log their calls, `drain` and `s` read a
/// helper out as text.
const PRELUDE: &str = r##"
var fails = [];
function check(name, f, want) {
  var got;
  try { got = f(); } catch (e) { got = 'THROW:' + (e && e.name) + ':' + (e && e.message); }
  if (got !== want) fails.push(name + ' => ' + got + ' (want ' + want + ')');
}
function thr(f) { try { f(); return 'no throw'; } catch (e) { return (e && e.name) || String(e); } }
function mk(vals, log, tag) {
  var i = 0, it = Object.create(Iterator.prototype);
  it.next = function () {
    log.push(tag + '.next');
    if (i < vals.length) return { value: vals[i++], done: false };
    return { value: undefined, done: true };
  };
  it['return'] = function () { log.push(tag + '.return'); return {}; };
  return it;
}
function iterable(vals, log, tag) {
  var o = {};
  o[Symbol.iterator] = function () { log.push(tag + '.open'); return mk(vals, log, tag); };
  return o;
}
function drain(h) { var out = []; for (var r = h.next(); !r.done; r = h.next()) out.push(r.value); return out; }
function s(x) { return Array.isArray(x) ? '[' + x.map(s).join() + ']' : String(x); }
function count(log, what) { return log.filter(function (x) { return x === what; }).length; }
true;
"##;

fn suite(body: &str) {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, PRELUDE),
        Outcome::Normal("true".to_string())
    );
    let source = format!("{body}\nfails.join(' ## ');");
    assert_eq!(
        eval_text(&mut agent, &realm, &source),
        Outcome::Normal("\"\"".to_string())
    );
}

/// `Iterator.concat` (`#sec-iterator.concat`) step by step: the order of the reads and of the
/// opens, `return` before and in the middle of a run, a bad `next`, result or iterator, the same
/// iterable twice, a String object, a `return` that throws or answers a non-object, and the
/// attributes of the property.
#[test]
#[cfg_attr(feature = "collect-every-safe-point", ignore = "default mode")]
fn concat_follows_the_draft() {
    suite(
        r##"
check('empty', function () { return s(drain(Iterator.concat())); }, '[]');
check('reads, in order, throw before any open', function () {
  var log = [];
  function g(tag) {
    var o = {};
    Object.defineProperty(o, Symbol.iterator, { get: function () {
      log.push('get' + tag);
      return function () { log.push('open' + tag); return mk([1], log, tag); };
    } });
    return o;
  }
  var t = thr(function () { Iterator.concat(g(1), g(2), 5, g(3)); });
  return t + '|' + log.join();
}, 'TypeError|get1,get2');
check('not callable or undefined or null or primitive', function () {
  var a = {}; a[Symbol.iterator] = 1;
  var b = {}; b[Symbol.iterator] = undefined;
  var c = {}; c[Symbol.iterator] = null;
  return [a, b, c, 'ab'].map(function (x) { return thr(function () { Iterator.concat(x); }); }).join();
}, 'TypeError,TypeError,TypeError,TypeError');
check('open is lazy', function () {
  var log = [], a = iterable([1], log, 'a'), b = iterable([2], log, 'b');
  var h = Iterator.concat(a, b), out = [log.join()];
  h.next(); out.push(log.join());
  h.next(); out.push(log.join());
  return out.join('|');
}, '|a.open,a.next|a.open,a.next,a.next,b.open,b.next');
check('return not started closes nothing', function () {
  var log = [], h = Iterator.concat(iterable([1], log, 'a'));
  var r = h.return();
  return r.done + '|' + log.join() + '|' + h.next().done;
}, 'true||true');
check('return in the middle closes inner once', function () {
  var log = [], h = Iterator.concat(iterable([1, 2], log, 'a'), iterable([3], log, 'b'));
  h.next(); h.return(); h.return();
  var n = h.next();
  return n.done + '|' + log.join();
}, 'true|a.open,a.next,a.return');
check('next not a function', function () {
  var o = {}; o[Symbol.iterator] = function () { return { next: 5 }; };
  var h = Iterator.concat(o);
  return thr(function () { h.next(); }) + '|' + h.next().done;
}, 'TypeError|true');
check('result not an object', function () {
  var o = {}; o[Symbol.iterator] = function () { return { next: function () { return 1; } }; };
  var h = Iterator.concat(o);
  return thr(function () { h.next(); });
}, 'TypeError');
check('iterator not an object', function () {
  var o = {}; o[Symbol.iterator] = function () { return 1; };
  var h = Iterator.concat(o);
  return thr(function () { h.next(); });
}, 'TypeError');
check('same iterable twice', function () { var a = [1, 2]; return s(drain(Iterator.concat(a, a))); }, '[1,2,1,2]');
check('String object', function () { return s(drain(Iterator.concat(new String('ab')))); }, '[a,b]');
check('return throws', function () {
  var o = {};
  o[Symbol.iterator] = function () { return { next: function () { return { value: 1, done: false }; }, 'return': function () { throw new RangeError('r'); } }; };
  var h = Iterator.concat(o); h.next();
  return thr(function () { h.return(); }) + '|' + h.next().done;
}, 'RangeError|true');
check('return result not an object', function () {
  var o = {};
  o[Symbol.iterator] = function () { return { next: function () { return { value: 1, done: false }; }, 'return': function () { return 1; } }; };
  var h = Iterator.concat(o); h.next();
  return thr(function () { h.return(); });
}, 'TypeError');
check('properties', function () {
  var d = Object.getOwnPropertyDescriptor(Iterator, 'concat');
  return [Iterator.concat.length, Iterator.concat.name, d.writable, d.enumerable, d.configurable, thr(function () { new Iterator.concat(); })].join();
}, '0,concat,true,false,true,TypeError');
"##,
    );
}

/// `Iterator.zip` (`#sec-iterator.zip`, `#sec-iteratorzip`) step by step: the options and the mode,
/// `padding` read only in `longest`, a padding longer, equal and shorter than the iterators, every
/// `strict` case, the reverse close of `shortest`, no second step of an iterator that ended in
/// `longest`, the first error of `return` winning, a throw completion winning, no iterators.
#[test]
#[cfg_attr(feature = "collect-every-safe-point", ignore = "default mode")]
fn zip_follows_the_draft() {
    suite(
        r##"
check('options and mode', function () {
  var r = [];
  r.push(thr(function () { Iterator.zip([], { mode: 'x' }); }));
  r.push(thr(function () { Iterator.zip([], { mode: 1 }); }));
  r.push(thr(function () { Iterator.zip([], { mode: new String('longest') }); }));
  r.push(thr(function () { Iterator.zip([], null); }));
  r.push(thr(function () { Iterator.zip([], 1); }));
  r.push(thr(function () { Iterator.zip([], 'strict'); }));
  r.push(thr(function () { Iterator.zip(1); }));
  r.push(thr(function () { Iterator.zip('ab'); }));
  r.push(thr(function () { Iterator.zip(); }));
  r.push(thr(function () { Iterator.zip([], undefined); }));
  r.push(thr(function () { Iterator.zip([], { mode: undefined }); }));
  r.push(thr(function () { Iterator.zip([], function () {}); }));
  return r.join();
}, 'TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,no throw,no throw,no throw');
check('padding read only in longest', function () {
  var log = [];
  Iterator.zip([], { mode: 'shortest', get padding() { log.push('p'); return 1; } });
  Iterator.zip([], { mode: 'strict', get padding() { log.push('p2'); return 1; } });
  var o3 = { get mode() { log.push('m'); return 'longest'; }, get padding() { log.push('p3'); return 1; } };
  var t = thr(function () { Iterator.zip([], o3); });
  return log.join() + '|' + t;
}, 'm,p3|TypeError');
check('an invalid padding opens nothing', function () {
  var log = [];
  var t = thr(function () { Iterator.zip([iterable([1], log, 'a')], { mode: 'longest', padding: 5 }); });
  return t + '|' + log.join();
}, 'TypeError|');
check('padding with more values than iterators is closed', function () {
  var log = [];
  Iterator.zip([iterable([1], log, 'a'), iterable([1, 2], log, 'b')], { mode: 'longest', padding: iterable(['x', 'y', 'z'], log, 'P') });
  return log.join();
}, 'a.open,b.open,P.open,P.next,P.next,P.return');
check('padding with fewer values pads undefined and is not closed', function () {
  var log = [];
  var h = Iterator.zip([iterable([], log, 'a'), iterable([1, 2], log, 'b'), iterable([], log, 'c')], { mode: 'longest', padding: iterable(['x'], log, 'P') });
  var r = drain(h);
  return s(r) + '|' + log.filter(function (x) { return x.charAt(0) === 'P'; }).join();
}, '[[x,1,undefined],[x,2,undefined]]|P.open,P.next,P.next');
check('longest rounds', function () {
  var log = [];
  var h = Iterator.zip([iterable([1], log, 'a'), iterable([1, 2, 3], log, 'b'), iterable([1, 2], log, 'c')], { mode: 'longest', padding: ['x', 'y', 'z'] });
  return s(drain(h));
}, '[[1,1,1],[x,2,2],[x,3,z]]');
check('longest: an ended iterator is not stepped again', function () {
  var log = [];
  var h = Iterator.zip([iterable([1], log, 'a'), iterable([1, 2, 3], log, 'b')], { mode: 'longest' });
  var r = drain(h);
  return s(r) + '|' + count(log, 'a.next') + '|' + count(log, 'b.next') + '|' + log.filter(function (x) { return /return/.test(x); }).length;
}, '[[1,1],[undefined,2],[undefined,3]]|2|4|0');
check('padding next throws closes the opened iterators', function () {
  var log = [];
  var pad = {}; pad[Symbol.iterator] = function () { return { next: function () { throw new RangeError('p'); }, 'return': function () { log.push('P.return'); return {}; } }; };
  var t = thr(function () { Iterator.zip([iterable([1], log, 'a'), iterable([1], log, 'b')], { mode: 'longest', padding: pad }); });
  return t + '|' + log.join();
}, 'RangeError|a.open,b.open,b.return,a.return');
check('padding iterator close throws closes the opened iterators', function () {
  var log = [];
  var pad = {}; pad[Symbol.iterator] = function () { return { next: function () { return { value: 1, done: false }; }, 'return': function () { log.push('P.return'); throw new RangeError('pr'); } }; };
  var t = thr(function () { Iterator.zip([iterable([1], log, 'a'), iterable([1], log, 'b')], { mode: 'longest', padding: pad }); });
  return t + '|' + log.join();
}, 'RangeError|a.open,b.open,P.return,b.return,a.return');
check('opening throws closes the open ones in reverse, not the input', function () {
  var log = [], i = 0, inp = Object.create(Iterator.prototype);
  inp.next = function () { log.push('in.next'); i++; if (i == 3) throw new Error('E'); return { value: iterable([1], log, 'i' + i), done: false }; };
  inp['return'] = function () { log.push('in.return'); return {}; };
  return thr(function () { Iterator.zip(inp); }) + '|' + log.join();
}, 'Error|in.next,i1.open,in.next,i2.open,in.next,i2.return,i1.return');
check('a refused iterable closes the input last', function () {
  var log = [], i = 0, inp = Object.create(Iterator.prototype);
  inp.next = function () { log.push('in.next'); i++; if (i == 3) return { value: 5, done: false }; return { value: iterable([1], log, 'i' + i), done: false }; };
  inp['return'] = function () { log.push('in.return'); return {}; };
  return thr(function () { Iterator.zip(inp); }) + '|' + log.join();
}, 'TypeError|in.next,i1.open,in.next,i2.open,in.next,i2.return,i1.return,in.return');
check('strict: the first ends, a later one does not', function () {
  var log = [], h = Iterator.zip([iterable([1], log, 'a'), iterable([1, 2], log, 'b')], { mode: 'strict' });
  h.next(); log.length = 0;
  var t = thr(function () { h.next(); });
  return t + '|' + log.join() + '|' + h.next().done;
}, 'TypeError|a.next,b.next,b.return|true');
check('strict: a later one ends first', function () {
  var log = [], h = Iterator.zip([iterable([1, 2], log, 'a'), iterable([1], log, 'b')], { mode: 'strict' });
  h.next(); log.length = 0;
  var t = thr(function () { h.next(); });
  return t + '|' + log.join();
}, 'TypeError|a.next,b.next,a.return');
check('strict: all end together', function () {
  var log = [], h = Iterator.zip([iterable([1], log, 'a'), iterable([1], log, 'b')], { mode: 'strict' });
  h.next(); log.length = 0;
  var r = h.next();
  return r.done + '|' + log.join();
}, 'true|a.next,b.next');
check('strict: the done getter of a later one throws', function () {
  var log = [], b = {};
  b[Symbol.iterator] = function () {
    var n = 0;
    return {
      next: function () { log.push('b.next'); n++; if (n == 1) return { value: 1, done: false }; return { get done() { throw new RangeError('d'); }, value: 0 }; },
      'return': function () { log.push('b.return'); return {}; }
    };
  };
  var h = Iterator.zip([iterable([1], log, 'a'), b], { mode: 'strict' });
  h.next(); log.length = 0;
  var t = thr(function () { h.next(); });
  return t + '|' + log.join();
}, 'RangeError|a.next,b.next');
check('shortest: closes the others in reverse, steps none after the ended one', function () {
  var log = [], h = Iterator.zip([iterable([1, 2], log, 'a'), iterable([1], log, 'b'), iterable([1, 2], log, 'c')]);
  h.next(); log.length = 0;
  var r = h.next();
  return r.done + '|' + log.join();
}, 'true|a.next,b.next,c.return,a.return');
check('return before the first next closes all in reverse, once', function () {
  var log = [], h = Iterator.zip([iterable([1], log, 'a'), iterable([1], log, 'b'), iterable([1], log, 'c')]);
  log.length = 0;
  var r = h.return(); h.return();
  return r.done + '|' + log.join() + '|' + h.next().done + '|' + log.length;
}, 'true|c.return,b.return,a.return|true|3');
check('return in the middle closes all in reverse', function () {
  var log = [], h = Iterator.zip([iterable([1, 2], log, 'a'), iterable([1, 2], log, 'b'), iterable([1, 2], log, 'c')]);
  h.next(); log.length = 0;
  h.return(); h.return();
  return log.join();
}, 'c.return,b.return,a.return');
function bad(tag, msg, log, nextThrowsAt) {
  var o = {}, n = 0;
  o[Symbol.iterator] = function () {
    return {
      next: function () { n++; if (n == nextThrowsAt) throw new Error('N'); return { value: 1, done: false }; },
      'return': function () { log.push(tag + '.return'); if (msg) throw new Error(msg); return {}; }
    };
  };
  return o;
}
check('return errors: all closed, the first wins', function () {
  var log = [], h = Iterator.zip([bad('a', 'A', log), bad('b', 'B', log), bad('c', 'C', log)]);
  h.next();
  var m; try { h.return(); } catch (e) { m = e.message; }
  return m + '|' + log.join();
}, 'C|c.return,b.return,a.return');
check('a throw completion wins over return errors', function () {
  var log = [], h = Iterator.zip([bad('a', 'A', log), bad('b', '', log, 2), bad('c', 'C', log)]);
  h.next();
  var m; try { h.next(); } catch (e) { m = e.message; }
  return m + '|' + log.join();
}, 'N|c.return,a.return');
check('no iterators', function () {
  return s(drain(Iterator.zip([]))) + s(drain(Iterator.zip([], { mode: 'longest' }))) + s(drain(Iterator.zip([], { mode: 'strict' })));
}, '[][][]');
check('rounds are new arrays', function () {
  var h = Iterator.zip([[1, 2], [3, 4]]);
  var a = h.next().value, b = h.next().value;
  a[0] = 'x';
  return (a !== b) + '|' + s(b) + '|' + Array.isArray(a) + '|' + h.next().done;
}, 'true|[2,4]|true|true');
check('the iterables object is an iterator of iterators', function () {
  var log = [];
  var h = Iterator.zip(mk([iterable([1], log, 'a'), iterable([2], log, 'b')], [], 'in'));
  return s(drain(h));
}, '[[1,2]]');
check('properties', function () {
  var d = Object.getOwnPropertyDescriptor(Iterator, 'zip');
  return [Iterator.zip.length, Iterator.zipKeyed.length, Iterator.zip.name, d.writable, d.enumerable, d.configurable, thr(function () { new Iterator.zip([]); })].join();
}, '1,1,zip,true,false,true,TypeError');
"##,
    );
}

/// `Iterator.zipKeyed` (`#sec-iterator.zipkeyed`) step by step: the order of the keys, the skipped
/// undefined and non-enumerable ones, the null prototype of the result, the order of the traps of
/// a Proxy, the padding read by key, and a strict mismatch that closes.
#[test]
#[cfg_attr(feature = "collect-every-safe-point", ignore = "default mode")]
fn zip_keyed_follows_the_draft() {
    suite(
        r##"
check('order, undefined skipped, non-enumerable skipped, null prototype', function () {
  var sym = Symbol('s'), log = [];
  var obj = { b: iterable([1], log, 'b'), a: iterable([2], log, 'a'), 1: iterable([3], log, 'one'), u: undefined };
  obj[sym] = iterable([4], log, 'sym');
  Object.defineProperty(obj, 'hidden', { value: iterable([5], log, 'hid'), enumerable: false });
  var r = Iterator.zipKeyed(obj).next().value;
  var keys = Reflect.ownKeys(r).map(function (k) { return typeof k == 'symbol' ? k.toString() : k; });
  return keys.join() + '|' + Object.getPrototypeOf(r) + '|' + r[1] + r.b + r.a + r[sym] + '|' + log.filter(function (x) { return /open/.test(x); }).join();
}, '1,b,a,Symbol(s)|null|3124|one.open,b.open,a.open,sym.open');
check('a throwing getter closes the opened in reverse', function () {
  var log = [], obj = { a: iterable([1], log, 'a'), b: iterable([1], log, 'b'), get c() { throw new RangeError('g'); } };
  return thr(function () { Iterator.zipKeyed(obj); }) + '|' + log.join();
}, 'RangeError|a.open,b.open,b.return,a.return');
check('a primitive value closes the opened', function () {
  var log = [], obj = { a: iterable([1], log, 'a'), b: 5 };
  return thr(function () { Iterator.zipKeyed(obj); }) + '|' + log.join();
}, 'TypeError|a.open,a.return');
check('proxy trap order', function () {
  var log = [], target = { a: [1], b: [2] };
  var p = new Proxy(target, {
    ownKeys: function (t) { log.push('ownKeys'); return Reflect.ownKeys(t); },
    getOwnPropertyDescriptor: function (t, k) { log.push('gopd:' + String(k)); return Reflect.getOwnPropertyDescriptor(t, k); },
    get: function (t, k, r) { log.push('get:' + String(k)); return Reflect.get(t, k, r); }
  });
  var h = Iterator.zipKeyed(p);
  return log.join() + '|' + s(Object.keys(h.next().value));
}, 'ownKeys,gopd:a,get:a,gopd:b,get:b|[a,b]');
check('padding is read by key, in the order of the keys', function () {
  var log = [], pad = new Proxy({ a: 'x', b: 'y', u: 'z' }, { get: function (t, k) { log.push('get:' + String(k)); return t[k]; } });
  var obj = { b: [1, 2], u: undefined, a: [1] };
  var h = Iterator.zipKeyed(obj, { mode: 'longest', padding: pad });
  var out = [];
  for (var r = h.next(); !r.done; r = h.next()) out.push(r.value.a + '/' + r.value.b);
  return out.join() + '|' + log.join();
}, '1/1,x/2|get:b,get:a');
check('padding missing key is undefined, a non-object padding refused', function () {
  var h = Iterator.zipKeyed({ a: [1], b: [] }, { mode: 'longest', padding: { a: 7 } });
  var r = h.next().value;
  return r.a + '|' + r.b + '|' + thr(function () { Iterator.zipKeyed({}, { mode: 'longest', padding: 'x' }); });
}, '1|undefined|TypeError');
check('zipKeyed of no keys', function () { return s(drain(Iterator.zipKeyed({}))) + thr(function () { Iterator.zipKeyed(1); }); }, '[]TypeError');
check('strict keyed mismatch closes the others', function () {
  var log = [], h = Iterator.zipKeyed({ a: iterable([1], log, 'a'), b: iterable([1, 2], log, 'b') }, { mode: 'strict' });
  h.next(); log.length = 0;
  return thr(function () { h.next(); }) + '|' + log.join();
}, 'TypeError|a.next,b.next,b.return');
"##,
    );
}

/// `Iterator.prototype.chunks` and `windows` (`#sec-iterator.prototype.chunks`,
/// `#sec-iterator.prototype.windows`) step by step: 17 sizes of each with the order of the close,
/// the `undersized` cases, chunks of 2, 2 and 1, the wraps of the ring, fresh arrays, `return`
/// after the partial yield and `next` after the end.
#[test]
#[cfg_attr(feature = "collect-every-safe-point", ignore = "default mode")]
fn chunks_and_windows_follow_the_draft() {
    suite(
        r##"
function seq(n, log, tag) { var a = []; for (var i = 1; i <= n; i++) a.push(i); return mk(a, log || [], tag || 'it'); }
function refusal(method, size, extra) {
  var log = [], it = Object.create(Iterator.prototype);
  Object.defineProperty(it, 'next', { get: function () { log.push('get next'); return function () { return { done: true }; }; } });
  it['return'] = function () { log.push('it.return'); return {}; };
  var kind = 'ok';
  try { Iterator.prototype[method].call(it, size, extra); } catch (e) { kind = e.name; }
  return kind + '|' + log.join();
}
var valueOfCalled = 0;
var sizes = [
  [0, 'RangeError|it.return'], [-1, 'RangeError|it.return'], [-0, 'RangeError|it.return'],
  [NaN, 'TypeError|it.return'], [1.5, 'TypeError|it.return'], [4294967295, 'ok|get next'],
  [4294967296, 'RangeError|it.return'], [Infinity, 'TypeError|it.return'], [-Infinity, 'TypeError|it.return'],
  ['2', 'TypeError|it.return'], [undefined, 'TypeError|it.return'], [null, 'TypeError|it.return'],
  [true, 'TypeError|it.return'], [Object(2), 'TypeError|it.return'],
  [{ valueOf: function () { valueOfCalled++; return 2; } }, 'TypeError|it.return'], [1, 'ok|get next'], [2, 'ok|get next']
];
['chunks', 'windows'].forEach(function (method) {
  sizes.forEach(function (c) {
    check(method + ' size ' + typeof c[0], function () { return refusal(method, c[0]); }, c[1]);
  });
});
check('valueOf never called', function () { return String(valueOfCalled); }, '0');
check('windows: size before undersized', function () { return refusal('windows', 0, 'x') + '#' + refusal('windows', 2, 'x'); }, 'RangeError|it.return#TypeError|it.return');
[[undefined, 'ok|get next'], ['only-full', 'ok|get next'], ['allow-partial', 'ok|get next'], ['x', 'TypeError|it.return'], [null, 'TypeError|it.return'],
 [new String('only-full'), 'TypeError|it.return'], [1, 'TypeError|it.return'], [{ toString: function () { valueOfCalled++; return 'only-full'; } }, 'TypeError|it.return'], [true, 'TypeError|it.return']
].forEach(function (c) {
  check('undersized ' + typeof c[0], function () { return refusal('windows', 2, c[0]); }, c[1]);
});
check('toString never called', function () { return String(valueOfCalled); }, '0');
check('chunks(2) over 5', function () { return s(drain(seq(5).chunks(2))); }, '[[1,2],[3,4],[5]]');
check('chunks(1) over 3', function () { return s(drain(seq(3).chunks(1))); }, '[[1],[2],[3]]');
check('chunks(5) over 5', function () { return s(drain(seq(5).chunks(5))); }, '[[1,2,3,4,5]]');
check('chunks over none', function () { return s(drain(seq(0).chunks(3))); }, '[]');
check('chunks(4294967295) over 3', function () { return s(drain(seq(3).chunks(4294967295))); }, '[[1,2,3]]');
check('windows(3) over 2', function () { return s(drain(seq(2).windows(3))) + s(drain(seq(2).windows(3, 'only-full'))); }, '[][]');
check('windows(3) allow-partial over 2', function () { return s(drain(seq(2).windows(3, 'allow-partial'))); }, '[[1,2]]');
check('windows(3) over 5', function () { return s(drain(seq(5).windows(3))); }, '[[1,2,3],[2,3,4],[3,4,5]]');
check('windows(3) allow-partial over 5 and over 3', function () { return s(drain(seq(5).windows(3, 'allow-partial'))) + s(drain(seq(3).windows(3, 'allow-partial'))); }, '[[1,2,3],[2,3,4],[3,4,5]][[1,2,3]]');
check('windows(1) over 3', function () { return s(drain(seq(3).windows(1))); }, '[[1],[2],[3]]');
check('windows(3) over 8, the ring keeps the order', function () { return s(drain(seq(8).windows(3))); }, '[[1,2,3],[2,3,4],[3,4,5],[4,5,6],[5,6,7],[6,7,8]]');
check('windows(4) over 11, the ring wraps twice', function () { return s(drain(seq(11).windows(4))); }, '[[1,2,3,4],[2,3,4,5],[3,4,5,6],[4,5,6,7],[5,6,7,8],[6,7,8,9],[7,8,9,10],[8,9,10,11]]');
check('windows over none', function () { return s(drain(seq(0).windows(2, 'allow-partial'))) + s(drain(seq(0).chunks(2))); }, '[][]');
check('windows are new arrays that share nothing', function () {
  var h = seq(5).windows(3), a = h.next().value, b = h.next().value;
  a.push(99); a[0] = 'x';
  var c = h.next().value;
  return (a !== b) + '|' + s(b) + '|' + a.length + '|' + s(c);
}, 'true|[2,3,4]|4|[3,4,5]');
check('chunks after a yield starts empty', function () {
  var h = seq(4).chunks(2), a = h.next().value, b = h.next().value;
  return s(a) + s(b) + h.next().done;
}, '[1,2][3,4]true');
check('return after the partial chunk closes nothing', function () {
  var log = [], h = mk([1, 2, 3], log, 'it').chunks(2);
  h.next(); var p = h.next().value; log.length = 0;
  var r = h.return(); h.return();
  return s(p) + '|' + r.done + '|' + log.join() + '|' + h.next().done + '|' + log.join();
}, '[3]|true||true|');
check('return after the partial window closes nothing', function () {
  var log = [], h = mk([1, 2], log, 'it').windows(3, 'allow-partial');
  var p = h.next().value; log.length = 0;
  h.return();
  return s(p) + '|' + log.join();
}, '[1,2]|');
check('return after a full chunk closes the underlying once', function () {
  var log = [], h = mk([1, 2, 3, 4], log, 'it').chunks(2);
  h.next(); log.length = 0;
  h.return(); h.return();
  return log.join() + '|' + h.next().done;
}, 'it.return|true');
check('return before the first next closes the underlying once', function () {
  var log = [], h = mk([1, 2, 3, 4], log, 'it').windows(2);
  h.return(); h.return();
  return log.join() + '|' + h.next().done + '|' + log.join();
}, 'it.return|true|it.return');
check('the underlying next throws after the buffer was filled', function () {
  var log = [], it = Object.create(Iterator.prototype), n = 0;
  it.next = function () { n++; if (n == 3) throw new RangeError('t'); return { value: n, done: false }; };
  it['return'] = function () { log.push('it.return'); return {}; };
  var h = it.chunks(5);
  return thr(function () { h.next(); }) + '|' + log.join() + '|' + h.next().done + '|' + n;
}, 'RangeError||true|3');
check('next after the end calls nothing', function () {
  var log = [], h = mk([1, 2, 3], log, 'it').windows(2);
  drain(h); var n = log.length;
  h.next(); h.next(); h.return();
  return String(log.length - n);
}, '0');
check('next after the end of chunks calls nothing', function () {
  var log = [], h = mk([1, 2, 3], log, 'it').chunks(2);
  drain(h); var n = log.length;
  h.next(); h.next(); h.return();
  return String(log.length - n);
}, '0');
check('a plain object with next', function () {
  var i = 0, o = { next: function () { i++; return { value: i, done: i > 3 }; } };
  return s(drain(Iterator.prototype.chunks.call(o, 2)));
}, '[[1,2],[3]]');
check('this not an object', function () {
  return [1, undefined, null, 'ab'].map(function (t) { return thr(function () { Iterator.prototype.chunks.call(t, 2); }) + thr(function () { Iterator.prototype.windows.call(t, 2); }); }).join();
}, 'TypeErrorTypeError,TypeErrorTypeError,TypeErrorTypeError,TypeErrorTypeError');
check('properties', function () {
  var d = Object.getOwnPropertyDescriptor(Iterator.prototype, 'chunks');
  return [Iterator.prototype.chunks.length, Iterator.prototype.windows.length, Iterator.prototype.chunks.name, Iterator.prototype.windows.name, d.writable, d.enumerable, d.configurable].join();
}, '1,1,chunks,windows,true,false,true');
"##,
    );
}

/// The helper protocol: a helper of a helper, a zip of zips, `next` and `return` called inside a
/// round (a TypeError), a `done` getter, and two zips that share one underlying iterator.
#[test]
#[cfg_attr(feature = "collect-every-safe-point", ignore = "default mode")]
fn the_helper_protocol_and_reentry() {
    suite(
        r##"
check('a helper of a helper closes the chain once', function () {
  var log = [], A = mk([1, 2, 3], log, 'A'), B = mk([1, 2, 3], log, 'B');
  var z = Iterator.zip([A.chunks(2), B.windows(2)]);
  z.return(); z.return();
  return log.join();
}, 'B.return,A.return');
check('a helper of a helper after a round', function () {
  var log = [], A = mk([1, 2, 3], log, 'A'), B = mk([1, 2, 3], log, 'B');
  var z = Iterator.zip([A.chunks(2), B.windows(2)]);
  var r = z.next().value; log.length = 0;
  z.return(); z.return();
  return s(r) + '|' + log.join();
}, '[[1,2],[1,2]]|B.return,A.return');
check('a zip of zips', function () {
  var log = [], z = Iterator.zip([Iterator.zip([mk([1, 2], log, 'a'), mk([3, 4], log, 'b')]), Iterator.concat([9, 8])]);
  var r = z.next().value; log.length = 0;
  z.return();
  return s(r) + '|' + log.join();
}, '[[1,3],9]|b.return,a.return');
check('next and return inside a round of the same zip', function () {
  var log = [], z, o = {};
  o[Symbol.iterator] = function () {
    return {
      next: function () { log.push(thr(function () { z.next(); }) + '/' + thr(function () { z.return(); })); return { value: 1, done: false }; },
      'return': function () { log.push('R'); return {}; }
    };
  };
  z = Iterator.zip([o, iterable([1, 2], log, 'b')]);
  var r = z.next();
  var first = s(r.value) + '|' + log.join();
  log.length = 0; z.return();
  return first + '|' + log.join();
}, '[1,1]|b.open,TypeError/TypeError,b.next|b.return,R');
check('next and return inside the done getter of a strict round', function () {
  var log = [], z, b = {};
  b[Symbol.iterator] = function () {
    var n = 0;
    return {
      next: function () { n++; if (n == 1) return { value: 1, done: false }; return { get done() { log.push(thr(function () { z.next(); }) + '/' + thr(function () { z.return(); })); return true; }, value: 0 }; },
      'return': function () { log.push('b.return'); return {}; }
    };
  };
  z = Iterator.zip([iterable([1], log, 'a'), b], { mode: 'strict' });
  z.next(); log.length = 0;
  var r = z.next();
  return r.done + '|' + log.join();
}, 'true|a.next,TypeError/TypeError');
check('next and return inside a window and a chunk and a concat', function () {
  var log = [], h;
  var it = Object.create(Iterator.prototype), n = 0;
  it.next = function () { n++; log.push(thr(function () { h.next(); }) + '/' + thr(function () { h.return(); })); return { value: n, done: n > 2 }; };
  it['return'] = function () { log.push('it.return'); return {}; };
  h = it.windows(2);
  var a = s(drain(h));
  n = 0; h = it.chunks(2);
  var b = s(drain(h));
  var o = {}; o[Symbol.iterator] = function () { n = 0; return it; };
  h = Iterator.concat(o);
  var c = s(drain(h));
  return a + b + c + '|' + count(log, 'TypeError/TypeError') + '|' + count(log, 'it.return');
}, '[[1,2]][[1,2]][1,2]|9|0');
check('a second zip that shares the underlying iterator', function () {
  var log = [], X = mk([1, 2, 3, 4], log, 'X'), B, Y = Object.create(Iterator.prototype);
  Y.next = function () { log.push('Y.next'); B.return(); return { value: 0, done: false }; };
  Y['return'] = function () { log.push('Y.return'); return {}; };
  B = Iterator.zip([X, mk([9, 9, 9], log, 'W')]);
  var A = Iterator.zip([Y, X]);
  var r = A.next();
  var first = s(r.value) + '|' + log.join();
  log.length = 0;
  A.return();
  return first + '|' + log.join() + '|' + B.next().done + '|' + A.next().done;
}, '[0,1]|Y.next,W.return,X.return,X.next|X.return,Y.return|true|true');
check('a second zip closes while this one closes', function () {
  var log = [], X = mk([1], log, 'X'), B;
  var Y = Object.create(Iterator.prototype);
  Y.next = function () { return { value: 0, done: false }; };
  Y['return'] = function () { log.push('Y.return'); B.return(); return {}; };
  B = Iterator.zip([X]);
  var A = Iterator.zip([X, Y]);
  A.next(); log.length = 0;
  A.return();
  return log.join();
}, 'Y.return,X.return,X.return');
"##,
    );
}

/// A termination in the middle of IteratorCloseAll and of the padding iteration runs no
/// further `return`, and the agent runs on.
#[test]
fn a_termination_inside_a_close_or_the_padding_runs_no_more_returns() {
    let mut small = limits();
    small.steps_per_entry = if COLLECTING { 400 } else { 20_000 };
    let mut agent = agent_with(small).unwrap();
    let realm = realm(&mut agent);
    let setup = r##"
var closes = [0, 0, 0];
function over(k, spinReturn, spinNext) {
  var o = {};
  o[Symbol.iterator] = function () {
    return {
      next: function () { if (spinNext) for (;;) {} return { value: k, done: false }; },
      'return': function () { closes[k]++; if (spinReturn) for (;;) {} return {}; }
    };
  };
  return o;
}
true;"##;
    assert_eq!(
        eval_text(&mut agent, &realm, setup),
        Outcome::Normal("true".to_string())
    );
    // `return` of the last iterator spins: closes[2] is 1, the others 0.
    for (source, expected) in [
        (
            "var z = Iterator.zip([over(0), over(1), over(2, true)]); z.next(); z.return();",
            "0,0,1",
        ),
        (
            "closes = [0, 0, 0]; var z = Iterator.zip([over(0), over(1), over(2, true)]); z.next(); \
             var e = {}; e[Symbol.iterator] = function () { return { next: function () { return { value: 0, done: false }; } }; };\
             Iterator.zip([over(0), over(1), over(2, false, true)]).next();",
            "0,0,0",
        ),
        (
            "closes = [0, 0, 0]; var pad = {}; pad[Symbol.iterator] = function () { return { next: function () { for (;;) {} } }; };\
             Iterator.zip([over(0), over(1), over(2)], { mode: 'longest', padding: pad });",
            "0,0,0",
        ),
        (
            "closes = [0, 0, 0]; Iterator.zipKeyed({ a: over(0), b: over(1), c: over(2, false, true) }).next();",
            "0,0,0",
        ),
    ] {
        closes_reset(&mut agent, &realm);
        assert_eq!(
            eval_text(&mut agent, &realm, source),
            Outcome::Terminated(Termination::StepBudget),
            "{source}"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, "closes.join();"),
            Outcome::Normal(format!("\"{expected}\"")),
            "{source}"
        );
        agent.collect().unwrap();
        assert_eq!(
            eval_text(&mut agent, &realm, "closes.join();"),
            Outcome::Normal(format!("\"{expected}\"")),
            "{source}: after a collection"
        );
    }
}

fn closes_reset(agent: &mut swell::Agent<support::host::TestHost>, realm: &swell::Realm) {
    assert_eq!(
        eval_text(agent, realm, "closes = [0, 0, 0]; true;"),
        Outcome::Normal("true".to_string())
    );
}

/// The step budget ends loops that read no instruction: `chunks` and `windows` of 2^32 - 1 over
/// an endless iterator, an endless iterable of iterables, and a concat of many empty iterables.
#[test]
fn loops_without_an_instruction_end_in_the_step_budget() {
    let mut small = limits();
    small.steps_per_entry = if COLLECTING { 3_000 } else { 20_000 };
    let mut agent = agent_with(small).unwrap();
    let realm = realm(&mut agent);
    let setup = "function endless() { return Array.prototype.values.call({ length: 4294967295 }); }\n\
                 function emptyIterable() { var o = {}; o[Symbol.iterator] = function () { return { next: function () { return { done: true }; } }; }; return o; }\n\
                 function endlessIterables() { var o = Object.create(Iterator.prototype); o.next = function () { return { value: [1], done: false }; }; return o; }\n\
                 true;";
    assert_eq!(
        eval_text(&mut agent, &realm, setup),
        Outcome::Normal("true".to_string())
    );
    for source in [
        "endless().chunks(4294967295).next();",
        "endless().windows(4294967295).next();",
        "endless().windows(4294967295, 'allow-partial').next();",
        "Iterator.zip(endlessIterables());",
        "var e = emptyIterable(); Iterator.concat.apply(undefined, new Array(200000).fill(e)).next();",
    ] {
        let outcome = eval_text(&mut agent, &realm, source);
        assert!(
            matches!(
                outcome,
                Outcome::Terminated(Termination::StepBudget | Termination::MemoryBudget)
            ),
            "{source}: {outcome:?}"
        );
        let steps = agent.last_entry_steps().unwrap();
        println!("{source}: {outcome:?} after {steps} steps");
        agent.collect().unwrap();
        assert_eq!(
            eval_text(&mut agent, &realm, "1"),
            Outcome::Normal("1".to_string())
        );
    }
}

/// Lists are credited when the helper goes: after a zip of many iterators, a round and a
/// `chunks` buffer that grew, dropped and collected, the heap reads what it read before.
#[test]
fn the_lists_are_credited_when_the_helper_is_dropped() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let n = if COLLECTING { 40 } else { 600 };
    let setup = format!(
        "var arr = new Array({n}).fill([1, 2]);\n\
         function endless() {{ return Array.prototype.values.call({{ length: 4294967295 }}); }}\n\
         var kinds = {{\n\
           control: function () {{ var a = arr.map(function (x) {{ return x.values(); }}); a[0].next(); }},\n\
           zip: function () {{ var z = Iterator.zip(arr); z.next(); }},\n\
           zipKeyed: function () {{ var k = Iterator.zipKeyed({{ a: [1], b: [2] }}); k.next(); }},\n\
           windows: function () {{ var w = endless().windows({n}); w.next(); }},\n\
           chunks: function () {{ var c = endless().chunks({n}); c.next(); }},\n\
           longest: function () {{ var l = Iterator.zip(arr, {{ mode: 'longest', padding: arr }}); l.next(); }},\n\
           concat: function () {{ var cc = Iterator.concat(arr, arr); cc.next(); }},\n\
           all: function () {{ kinds.zip(); kinds.zipKeyed(); kinds.windows(); kinds.chunks(); kinds.longest(); kinds.concat(); }}\n\
         }};\n\
         true;"
    );
    assert_eq!(
        eval_text(&mut agent, &realm, &setup),
        Outcome::Normal("true".to_string())
    );
    let mut leaks = Vec::new();
    for kind in [
        "control", "zip", "zipKeyed", "windows", "chunks", "longest", "concat", "all",
    ] {
        let run = format!("kinds.{kind}(); true;");
        assert_eq!(
            eval_text(&mut agent, &realm, &run),
            Outcome::Normal("true".to_string())
        );
        agent.collect().unwrap();
        let base = agent.heap_bytes().unwrap();
        let mut readings = Vec::new();
        for _ in 0..3 {
            assert_eq!(
                eval_text(&mut agent, &realm, &run),
                Outcome::Normal("true".to_string())
            );
            agent.collect().unwrap();
            readings.push(agent.heap_bytes().unwrap());
        }
        println!("{kind}: base {base}, after each run {readings:?}");
        if !readings.iter().all(|&after| after == base) {
            leaks.push(format!("{kind}: base {base}, after each run {readings:?}"));
        }
    }
    assert!(leaks.is_empty(), "{leaks:#?}");
}

/// Values only the helper holds, in a round that grows `pending`, a `keys` list of Symbols
/// and Strings made at run time, and the buffers of `chunks` and `windows`: they survive a
/// collection between entries (and, in the collect mode, at every safe point inside).
#[test]
fn values_only_the_helper_holds_survive_a_growth_and_a_collection() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let n = 18;
    let setup = format!(
        "function fresh(i) {{ var it = Object.create(Iterator.prototype); it.next = function () {{ var o = {{ tag: 't' + i }}; o.mark = i; return {{ value: o, done: false }}; }}; return it; }}\n\
         function many() {{ var a = []; for (var i = 0; i < {n}; i++) a.push(fresh(i)); return a; }}\n\
         function keyed() {{ var o = {{}}; for (var i = 0; i < {n}; i++) {{ o[i % 2 ? Symbol('k' + i) : 'k' + i + 'x'] = [{{ tag: 'v' + i }}]; }} return o; }}\n\
         function seqf(m) {{ var i = 0, it = Object.create(Iterator.prototype); it.next = function () {{ i++; return {{ value: {{ tag: 'w' + i }}, done: i > m }}; }}; return it; }}\n\
         true;"
    );
    assert_eq!(
        eval_text(&mut agent, &realm, &setup),
        Outcome::Normal("true".to_string())
    );
    let steps: &[(&str, &str)] = &[
        ("var z = Iterator.zip(many()); true;", "true"),
        (
            "var r = z.next().value; r.length + ':' + r.map(function (o) { return o.mark; }).join();",
            "\"18:0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17\"",
        ),
        (
            "var l = Iterator.zip(many(), { mode: 'longest', padding: [{ tag: 'p' }] }); var q = l.next().value; q.length + ':' + q[17].tag;",
            "\"18:t17\"",
        ),
        ("var kz = Iterator.zipKeyed(keyed()); true;", "true"),
        (
            "var kr = kz.next().value; var ks = Reflect.ownKeys(kr); ks.length + ':' + ks.map(function (k) { return typeof k == 'symbol' ? k.description : k; }).join() + ':' + ks.map(function (k) { return kr[k].tag; }).join();",
            "\"18:k0x,k2x,k4x,k6x,k8x,k10x,k12x,k14x,k16x,k1,k3,k5,k7,k9,k11,k13,k15,k17:v0,v2,v4,v6,v8,v10,v12,v14,v16,v1,v3,v5,v7,v9,v11,v13,v15,v17\"",
        ),
        (
            "var wz = seqf(20).windows(18); var cz = seqf(20).chunks(18); true;",
            "true",
        ),
        (
            "var w1 = wz.next().value, c1 = cz.next().value; w1.map(function (o) { return o.tag; }).join() === c1.map(function (o) { return o.tag; }).join() && w1.length === 18;",
            "true",
        ),
        (
            "var w2 = wz.next().value, c2 = cz.next().value; w2[0].tag + w2[17].tag + c2[0].tag + c2.length;",
            "\"w2w19w192\"",
        ),
    ];
    for (source, expected) in steps {
        assert_eq!(
            eval_text(&mut agent, &realm, source),
            Outcome::Normal((*expected).to_string()),
            "{source}"
        );
        agent.collect().unwrap();
    }
}

/// The bytes of one value in a buffer: `size_of::<Value>()`, which `value.rs` holds at 16.
const VALUE_BYTES: usize = 16;

/// The room of a buffer is capped at the size the script named (`grow` with `most`): the buffer of
/// `chunks(100)` is charged 100 values, 1,600 bytes, and that of `chunks(128)` 128 values, 2,048
/// bytes, so the heap with the helper alive reads 28 values, 448 bytes, higher for the second:
/// 28 is 128 - 100. Without the cap both double to 128 (16, 32, 64, 128) and read the same. The
/// same for `windows`. The heap is read after a collection with the helper alive, and again with
/// it dropped, which must read the base.
#[test]
fn a_buffer_grows_to_the_size_and_no_further() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "function endless() { return Array.prototype.values.call({ length: 4294967295 }); }\n\
             var h = endless().chunks(3); h.next(); h = endless().windows(3); h.next(); h = null; true;"
        ),
        Outcome::Normal("true".to_string())
    );
    let calls = ["chunks(100)", "chunks(128)", "windows(100)", "windows(128)"];
    for call in calls {
        let source = format!("h = endless().{call}; h.next(); h = null; true;");
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            Outcome::Normal("true".to_string())
        );
    }
    agent.collect().unwrap();
    let base = agent.heap_bytes().unwrap();
    let mut readings = Vec::new();
    for call in calls {
        let source = format!("h = endless().{call}; h.next(); true;");
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            Outcome::Normal("true".to_string())
        );
        agent.collect().unwrap();
        readings.push(agent.heap_bytes().unwrap() - base);
        assert_eq!(
            eval_text(&mut agent, &realm, "h = null; true;"),
            Outcome::Normal("true".to_string())
        );
        agent.collect().unwrap();
        assert_eq!(agent.heap_bytes().unwrap(), base, "{call}: dropped");
    }
    println!("heap above the base with the helper alive: {readings:?}");
    for (small, large, what) in [(0, 1, "chunks"), (2, 3, "windows")] {
        assert_eq!(
            readings[large] - readings[small],
            28 * VALUE_BYTES as u64,
            "{what}: 100 -> {}, 128 -> {} bytes",
            readings[small],
            readings[large]
        );
    }
}
